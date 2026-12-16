use super::super::{control_flow::name, literals::unwrap_ast};
use crate::{
    facts::DynamoOpKind,
    flow_index::{Binding, FlowIndex, Response},
};
use oxc_ast::ast::{
    AssignmentExpression, AssignmentTarget, BindingPattern, Expression, ObjectPropertyKind,
    ReturnStatement, Statement, StaticMemberExpression, VariableDeclaration,
    VariableDeclarationKind,
};
use oxc_ast_visit::Visit;

const CURSOR: u8 = 1;
const KEYS: u8 = 2;
const ITEMS: u8 = 4;

fn mask(field: &str) -> u8 {
    match field {
        "LastEvaluatedKey" => CURSOR,
        "UnprocessedKeys" => KEYS,
        "UnprocessedItems" => ITEMS,
        _ => 0,
    }
}

impl Response {
    pub(crate) fn lost_field(&self, op: DynamoOpKind) -> bool {
        let relevant = match op {
            DynamoOpKind::BatchGetItem => KEYS,
            DynamoOpKind::BatchWriteItem => ITEMS,
            _ => CURSOR,
        };
        self.missing & relevant != 0
    }
}

impl FlowIndex {
    pub(super) fn remember_properties(&mut self, decl: &VariableDeclaration<'_>) {
        if decl.kind != VariableDeclarationKind::Const {
            return;
        }
        for var in &decl.declarations {
            if let (BindingPattern::BindingIdentifier(id), Some(Expression::StringLiteral(key))) =
                (&var.id, var.init.as_ref().map(unwrap_ast))
            {
                let field = mask(key.value.as_str().unwrap_or_default());
                self.bind_value(id.name.to_string(), Some(Binding::PropertyKey(field)));
            }
        }
    }

    fn computed(&self, expr: &Expression<'_>) -> u8 {
        match unwrap_ast(expr) {
            Expression::StringLiteral(key) => mask(key.value.as_str().unwrap_or_default()),
            Expression::Identifier(id) => match self.binding(&id.name) {
                Some(Binding::PropertyKey(field)) => field,
                _ => CURSOR | KEYS | ITEMS,
            },
            _ => CURSOR | KEYS | ITEMS,
        }
    }

    fn remove(&mut self, object: &Expression<'_>, fields: u8) {
        if let Some(Binding::Call(key)) = name(object).and_then(|id| self.binding(&id)) {
            *self.mutations.entry(key).or_default() |= fields;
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
        self.remove(object, fields);
        true
    }

    pub(super) fn read_field(&mut self, member: &StaticMemberExpression<'_>) {
        if let Some(Binding::Call(key)) = name(&member.object).and_then(|id| self.binding(&id)) {
            let field = member.property.name.as_str();
            if self.mutations.get(&key).copied().unwrap_or_default() & mask(field) == 0 {
                self.calls.entry(key).or_default().observe(field);
            }
        }
    }

    fn returned_value(&mut self, value: &Expression<'_>) {
        if let Some(Binding::Call(key)) = name(value).and_then(|id| self.binding(&id)) {
            let response = self.calls.entry(key).or_default();
            response.returned = true;
            response.missing |= self.mutations.get(&key).copied().unwrap_or_default();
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

    pub(super) fn visit_branch<'a>(&mut self, stmt: &Statement<'a>) {
        // A returning branch cannot change the response on the fallthrough path.
        let saved = super::super::bounds::exits(stmt, false).then(|| self.mutations.clone());
        self.visit_statement(stmt);
        if let Some(previous) = saved {
            self.mutations = previous;
        }
    }
}
