use super::super::{control_flow::name, literals::unwrap_ast};
use crate::flow_index::{subset_mask, Binding, FlowIndex, CURSOR, ITEMS, KEYS};
use oxc_ast::ast::{
    AssignmentExpression, AssignmentTarget, BindingPattern, Expression, FormalParameters,
    ObjectPropertyKind, ReturnStatement, VariableDeclaration, VariableDeclarationKind,
};
use oxc_ast_visit::Visit;

fn mask(field: &str) -> u8 {
    match field {
        "LastEvaluatedKey" => CURSOR,
        _ => subset_mask(field),
    }
}

impl FlowIndex {
    pub(super) fn remember_constants(&mut self, decl: &VariableDeclaration<'_>) {
        if decl.kind != VariableDeclarationKind::Const {
            return;
        }
        for var in &decl.declarations {
            let (BindingPattern::BindingIdentifier(id), Some(value)) =
                (&var.id, var.init.as_ref().map(unwrap_ast))
            else {
                continue;
            };
            let binding = match value {
                Expression::StringLiteral(key) => {
                    Binding::PropertyKey(mask(key.value.as_str().unwrap_or_default()))
                }
                Expression::NumericLiteral(_) => Binding::NumericConstant,
                _ => continue,
            };
            self.bind_value(id.name.to_string(), Some(binding));
        }
    }

    fn computed(&self, expr: &Expression<'_>) -> u8 {
        match unwrap_ast(expr) {
            Expression::StringLiteral(key) => mask(key.value.as_str().unwrap_or_default()),
            Expression::Identifier(id) => match self
                .scopes
                .iter()
                .rev()
                .find_map(|scope| scope.get(id.name.as_str()))
                .copied()
                .flatten()
            {
                Some(Binding::PropertyKey(field)) => field,
                _ => CURSOR | KEYS | ITEMS,
            },
            _ => CURSOR | KEYS | ITEMS,
        }
    }

    fn remove(&mut self, object: &Expression<'_>, fields: u8) {
        let binding = name(object).and_then(|id| self.binding(&id));
        if let Some(binding @ Binding::ResponseAlternatives(_)) = binding {
            if fields & CURSOR != 0 {
                self.strip_joined_cursor(binding);
            }
        }
        if let Some(Binding::Call(key)) = binding {
            if fields & (KEYS | ITEMS) != 0 {
                self.strip_batch_response(key);
            }
            let state = self.mutations.entry(key).or_default();
            state.removed |= fields & !state.read;
            state.stripped |= fields;
            if state.pending_items {
                self.calls.entry(key).or_default().loss.unread |= state.removed & CURSOR;
            }
        }
    }

    pub(super) fn delete_field<'a>(&mut self, expr: &Expression<'a>) -> bool {
        match unwrap_ast(expr) {
            Expression::StaticMemberExpression(m) => {
                self.visit_expression(&m.object);
                self.remove(&m.object, mask(&m.property.name));
            }
            Expression::ComputedMemberExpression(m) => {
                self.visit_expression(&m.object);
                self.visit_expression(&m.expression);
                self.remove(&m.object, self.computed(&m.expression));
            }
            _ => return false,
        }
        true
    }

    pub(super) fn replace_field<'a>(&mut self, expr: &AssignmentExpression<'a>) -> bool {
        let (object, field, computed) = match &expr.left {
            AssignmentTarget::StaticMemberExpression(m) => {
                (&m.object, mask(&m.property.name), None)
            }
            AssignmentTarget::ComputedMemberExpression(m) => (&m.object, 0, Some(&m.expression)),
            _ => return false,
        };
        self.visit_expression(object);
        let fields = computed.map_or(field, |key| {
            self.visit_expression(key);
            self.computed(key)
        });
        // The original value is still readable while the RHS is evaluated.
        self.visit_expression(&expr.right);
        // Defaulting cannot overwrite an existing map or continuation key.
        use oxc_syntax::operator::AssignmentOperator::{LogicalNullish, LogicalOr};
        if !matches!(expr.operator, LogicalNullish | LogicalOr) {
            self.remove(object, fields);
        }
        true
    }

    pub(super) fn read_field(&mut self, object: &Expression<'_>, field: &str) {
        match name(object).and_then(|id| self.binding(&id)) {
            Some(Binding::Call(key)) => self.observe_response_field(key, field),
            Some(binding @ Binding::ResponseAlternatives(_)) if field == "Items" => {
                self.flag_ambiguous_items(binding);
            }
            _ => {}
        }
    }

    pub(in crate::ts) fn observe_response_field(&mut self, key: usize, field: &str) {
        let bit = mask(field);
        if bit & (KEYS | ITEMS) != 0 {
            if let Some(paths) = self.batch_paths() {
                paths.observe_leftovers(key);
            }
        }
        let state = self.mutations.entry(key).or_default();
        let response = self.calls.entry(key).or_default();
        if field == "Items" {
            state.pending_items |= state.read & CURSOR == 0;
            response.loss.unread |= state.removed & CURSOR;
        }
        if state.stripped & bit == 0 {
            state.read |= bit;
            if bit == CURSOR {
                state.pending_items = false;
            }
            response.observe(field);
        }
    }

    fn returned_value(&mut self, value: &Expression<'_>) {
        // Only credit a literal token returned directly, never a computed write target.
        if let Expression::ComputedMemberExpression(member) = unwrap_ast(value) {
            if matches!(member.static_property_name(), Some(key) if key == "LastEvaluatedKey") {
                self.read_field(&member.object, "LastEvaluatedKey");
            }
        }
        if let Some(Binding::Call(key)) = name(value).and_then(|id| self.binding(&id)) {
            let response = self.calls.entry(key).or_default();
            response.returned = true;
            if let Some(state) = self.mutations.get(&key) {
                response.loss.unread |= state.removed;
                response.loss.stripped |= state.stripped;
            }
        }
    }

    pub(super) fn return_response(&mut self, stmt: &ReturnStatement<'_>) {
        if let Some(value) = &stmt.argument {
            self.returned_value(value);
            if let Expression::ObjectExpression(obj) = value {
                for prop in &obj.properties {
                    if let ObjectPropertyKind::ObjectProperty(p) = prop {
                        self.returned_value(&p.value);
                    }
                }
            }
        }
    }

    pub(super) fn response_scope(
        &mut self,
        params: &FormalParameters<'_>,
        walk: impl FnOnce(&mut Self),
    ) {
        let mutations = std::mem::take(&mut self.mutations);
        // Only computed property keys may refer to constants outside this function.
        let base = std::mem::replace(&mut self.function_base, self.scopes.len());
        self.push();
        let patterns = params
            .items
            .iter()
            .map(|p| &p.pattern)
            .chain(params.rest.iter().map(|rest| &rest.rest.argument));
        for id in patterns.flat_map(|p| p.get_binding_identifiers()) {
            self.declare(id.name.as_str(), id.span.start as usize);
            self.bind_value(id.name.to_string(), None);
        }
        walk(self);
        self.pop();
        self.function_base = base;
        self.mutations = mutations;
    }
}
