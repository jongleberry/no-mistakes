use super::{binding_names, Calls, Flow, Origin};
use crate::ts_resources::assignment_targets::assignment_target_names;
use no_mistakes_ts_facts::ast::property_key_name;
use oxc_ast::ast::{
    AssignmentExpression, AssignmentTarget, BindingPattern, ForOfStatement, ForStatementLeft,
    VariableDeclaration,
};
use oxc_ast::ast::{AssignmentTargetMaybeDefault, AssignmentTargetProperty, Expression};
use oxc_ast_visit::Visit;

impl<'a> Calls<'a> {
    pub(super) fn with_default(
        &self,
        value: Origin<'a>,
        default: Option<&'a Expression<'a>>,
    ) -> Origin<'a> {
        match default {
            Some(expr) => value.either(self.origin(expr)),
            None => value,
        }
    }

    pub(super) fn bind_pattern(&mut self, pattern: &'a BindingPattern<'a>, origin: Origin<'a>) {
        if let BindingPattern::AssignmentPattern(default) = pattern {
            self.bind_pattern(
                &default.left,
                self.with_default(origin, Some(&default.right)),
            );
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
        if let BindingPattern::ObjectPattern(object) = pattern {
            for property in &object.properties {
                let key = property_key_name(&property.key);
                self.bind_pattern(&property.value, origin.field(key.as_deref()));
            }
            if let Some(rest) = &object.rest {
                self.bind_pattern(&rest.argument, origin.rest());
            }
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
    fn argument_pattern(&mut self, pattern: &'a BindingPattern<'a>, values: &[Flow]) {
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
        self.assign_target(&assign.left, self.origin(&assign.right));
    }

    fn assign_target(&mut self, target: &'a AssignmentTarget<'a>, origin: Origin<'a>) {
        if let AssignmentTarget::AssignmentTargetIdentifier(id) = target {
            self.write(id.name.as_str(), origin);
        } else if let AssignmentTarget::ArrayAssignmentTarget(array) = target {
            for (index, item) in array.elements.iter().enumerate() {
                if let Some(target) = item.as_assignment_target_maybe_default() {
                    self.assign_element(target, origin.field(Some(&index.to_string())));
                }
            }
            if let Some(rest) = &array.rest {
                self.assign_target(&rest.target, origin.rest());
            }
        } else if let AssignmentTarget::StaticMemberExpression(member) = target {
            let Expression::Identifier(id) = &member.object else {
                return;
            };
            if let Some(Origin::Fields(fields, total)) = self.binding_mut(id.name.as_str()) {
                let field = fields.entry(member.property.name.to_string()).or_default();
                *field = field.combine(origin.flow());
                *total = total.combine(origin.flow());
            }
        } else if let AssignmentTarget::ObjectAssignmentTarget(object) = target {
            for prop in &object.properties {
                match prop {
                    AssignmentTargetProperty::AssignmentTargetPropertyIdentifier(prop) => {
                        let name = prop.binding.name.as_str();
                        let value = origin.field(Some(name));
                        self.write(name, self.with_default(value, prop.init.as_ref()));
                    }
                    AssignmentTargetProperty::AssignmentTargetPropertyProperty(prop) => {
                        let key = property_key_name(&prop.name);
                        let value = origin.field(key.as_deref());
                        self.assign_element(&prop.binding, value);
                    }
                }
            }
            if let Some(rest) = &object.rest {
                self.assign_target(&rest.target, origin.rest());
            }
        } else if origin.flow() == Flow::Pair {
            for name in assignment_target_names(target) {
                self.write(&name, origin.clone());
            }
        }
    }

    fn assign_element(&mut self, item: &'a AssignmentTargetMaybeDefault<'a>, value: Origin<'a>) {
        if let AssignmentTargetMaybeDefault::AssignmentTargetWithDefault(default) = item {
            self.assign_target(
                &default.binding,
                self.with_default(value, Some(&default.init)),
            );
        } else if let Some(target) = item.as_assignment_target() {
            self.assign_target(target, value);
        }
    }

    fn binding_mut(&mut self, name: &str) -> Option<&mut Origin<'a>> {
        let index = std::iter::successors(Some(self.current), |index| self.scopes[*index].parent)
            .find(|index| self.scopes[*index].bindings.contains_key(name))?;
        self.scopes[index].bindings.get_mut(name)
    }

    fn write(&mut self, name: &str, origin: Origin<'a>) {
        if let Some(previous) = self.binding_mut(name) {
            *previous = previous.clone().either(origin);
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
