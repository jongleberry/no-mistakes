use super::{binding_names, Calls, Flow, Origin};
use crate::ts_resources::assignment_targets::assignment_target_names;
use oxc_ast::ast::{
    AssignmentExpression, AssignmentTarget, BindingPattern, ForOfStatement, ForStatementLeft,
    VariableDeclaration,
};
use oxc_ast_visit::Visit;

impl<'a> Calls<'a> {
    pub(super) fn bind_pattern(&mut self, pattern: &BindingPattern<'_>, origin: Origin<'a>) {
        if let BindingPattern::AssignmentPattern(default) = pattern {
            self.bind_pattern(&default.left, origin);
            return;
        }
        if let BindingPattern::BindingIdentifier(id) = pattern {
            self.bind(id.name.to_string(), origin);
            return;
        }
        // A field of either HTTP object is data. A container carrying both
        // can yield the request itself. Keep module proofs for require patterns.
        if let Origin::Arguments(values) = &origin {
            self.argument_pattern(pattern, values);
            return;
        }
        let origin = match origin.flow() {
            Flow::Request | Flow::Response => Origin::Unknown,
            _ => origin,
        };
        for name in binding_names(pattern) {
            self.bind(name, origin.clone());
        }
    }

    // Preserve argument positions so a nested read of arguments[0].user
    // drops the request proof, whereas arguments[0] alone keeps it.
    fn argument_pattern(&mut self, pattern: &BindingPattern<'_>, values: &[Flow]) {
        let at = |index: usize| Origin::Value(values.get(index).copied().unwrap_or_default());
        if let BindingPattern::ArrayPattern(array) = pattern {
            for (index, item) in array.elements.iter().enumerate() {
                if let Some(item) = item.as_binding_pattern() {
                    self.bind_pattern(item, at(index));
                }
            }
            if let Some(rest) = &array.rest {
                let tail = values.get(array.elements.len()..).unwrap_or_default();
                self.bind_pattern(&rest.argument, Origin::Arguments(tail.to_vec()));
            }
        } else if let BindingPattern::ObjectPattern(object) = pattern {
            let mut remaining = values.to_vec();
            for property in &object.properties {
                let index = no_mistakes_ts_facts::ast::property_key_name(&property.key)
                    .and_then(|key| key.parse::<usize>().ok());
                if let Some(slot) = index.and_then(|i| remaining.get_mut(i)) {
                    *slot = Flow::None;
                }
                self.bind_pattern(&property.value, index.map_or(Origin::Unknown, at));
            }
            if let Some(rest) = &object.rest {
                self.bind_pattern(&rest.argument, Origin::Arguments(remaining));
            }
        }
    }

    pub(super) fn variables(&mut self, vars: &'a VariableDeclaration<'a>) {
        for var in &vars.declarations {
            let origin = var
                .init
                .as_ref()
                .map(|expr| self.origin(expr))
                .unwrap_or_default();
            self.bind_pattern(&var.id, origin);
        }
    }

    pub(super) fn assign(&mut self, assign: &'a AssignmentExpression<'a>) {
        let origin = self.origin(&assign.right);
        if let AssignmentTarget::AssignmentTargetIdentifier(id) = &assign.left {
            self.write(id.name.as_str(), origin);
        } else if origin.flow() == Flow::Pair {
            for name in assignment_target_names(&assign.left) {
                self.write(&name, origin.clone());
            }
        }
    }

    fn write(&mut self, name: &str, origin: Origin<'a>) {
        let mut scope = Some(self.current);
        while let Some(index) = scope {
            let bindings = &mut self.scopes[index];
            if let Some(previous) = bindings.bindings.get_mut(name) {
                *previous = previous.clone().either(origin);
                break;
            }
            scope = bindings.parent;
        }
    }

    pub(super) fn for_of(&mut self, stmt: &'a ForOfStatement<'a>) {
        let outer = self.current;
        self.visit_expression(&stmt.right);
        let source = self.flow(&stmt.right);
        self.push_scope();
        self.visit_for_statement_left(&stmt.left);
        if let ForStatementLeft::VariableDeclaration(vars) = &stmt.left {
            for var in &vars.declarations {
                self.bind_pattern(&var.id, Origin::Value(source));
            }
        }
        self.visit_statement(&stmt.body);
        self.current = outer;
    }
}
