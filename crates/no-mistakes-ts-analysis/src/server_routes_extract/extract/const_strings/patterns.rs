use super::super::helpers::{binding_name, binding_names};
use super::{Callable, ConstStringScopes, HonoExport, LocalValue};
use crate::ts_resources::assignment_targets::assignment_target_names;
use oxc_ast::ast::{AssignmentTarget, BindingPattern, Expression, FormalParameters};

impl ConstStringScopes {
    pub(in crate::server_routes_extract::extract) fn clear_binding(&mut self, name: &str) {
        if let Some(scope) = self.scopes.last_mut() {
            scope.insert(name.to_string(), LocalValue::Unknown);
        }
    }

    pub(in crate::server_routes_extract::extract) fn clear_pattern(
        &mut self,
        pattern: &BindingPattern<'_>,
    ) {
        for name in binding_names(pattern) {
            self.clear_binding(&name);
        }
    }
    pub(in crate::server_routes_extract::extract) fn clear_params(
        &mut self,
        params: &FormalParameters<'_>,
        key: Option<&String>,
    ) {
        let first = params.items.first().and_then(|p| binding_name(&p.pattern));
        let shadows = first.as_deref().is_some_and(|name| self.is_receiver(name));
        for param in &params.items {
            self.clear_pattern(&param.pattern);
        }
        if let (Some(scope), Some(name)) = (self.scopes.last_mut(), first) {
            // Resolve before recording any routes, loaders or child mounts.
            let receiver = key.cloned().unwrap_or_else(|| {
                if shadows {
                    format!("plugin@{}", params.span.start)
                } else {
                    name.clone()
                }
            });
            scope.insert(name, LocalValue::Receiver(receiver));
        }
        if let Some(first) = params.items.first() {
            self.enter_loop(&first.pattern);
        }
        if let Some(rest) = &params.rest {
            self.clear_pattern(&rest.rest.argument);
        }
    }

    pub(in crate::server_routes_extract::extract) fn clear_assignment_target(
        &mut self,
        target: &AssignmentTarget<'_>,
    ) {
        if let Some(member) = target.as_member_expression() {
            self.invalidate_list(member.object());
        }
        for name in assignment_target_names(target) {
            self.clear_reassigned(&name);
        }
    }
    pub(super) fn iterable<'a>(
        &self,
        expr: &'a Expression<'a>,
    ) -> Option<(&'a str, &'a Expression<'a>)> {
        let Expression::CallExpression(call) = expr.get_inner_expression() else {
            return None;
        };
        let Expression::StaticMemberExpression(member) = &call.callee else {
            return None;
        };
        if !member.object.is_specific_id("Object")
            || !self.is_unbound("Object")
            || !matches!(member.property.name.as_str(), "keys" | "entries")
        {
            return None;
        }
        let [arg] = call.arguments.as_slice() else {
            return None;
        };
        Some((
            member.property.name.as_str(),
            arg.as_expression()?.get_inner_expression(),
        ))
    }

    pub(super) fn invalidate_list(&mut self, mut expr: &Expression<'_>) {
        while let Some(member) = expr.get_inner_expression().as_member_expression() {
            expr = member.object();
        }
        if let Expression::Identifier(id) = expr.get_inner_expression() {
            if matches!(self.lookup(id.name.as_str()), Some(LocalValue::List(_))) {
                self.clear_reassigned(id.name.as_str());
            }
        }
    }

    fn clear_reassigned(&mut self, name: &str) {
        if let Some(value) = self
            .scopes
            .iter_mut()
            .rev()
            .find_map(|scope| scope.get_mut(name))
        {
            // A call still needs a path warning, but the binding may no longer be callable.
            *value = match value {
                LocalValue::Function(Callable::Direct(HonoExport::PathBuilder(_)), _)
                | LocalValue::ReassignedBuilder => LocalValue::ReassignedBuilder,
                _ => LocalValue::Unknown,
            };
        } else {
            self.clear_binding(name);
        }
    }
}
