use super::is_stable_primitive;
use crate::codebase::ts_source::unwrap_ts_wrappers;
use crate::integration_tests::test_config::shared_project_arrays::ExprMap;
use oxc_ast::ast::{
    AssignmentTargetPropertyIdentifier, CallExpression, Expression, FunctionBody, NewExpression,
    SimpleAssignmentTarget, UnaryExpression, VariableDeclarator,
};
use oxc_ast_visit::{walk, Visit};
use std::collections::BTreeSet;

pub(in crate::integration_tests::test_config) fn body_written_locals(
    body: &FunctionBody<'_>,
    body_bindings: &ExprMap<'_>,
) -> BTreeSet<String> {
    if body_bindings.is_empty() {
        return BTreeSet::new();
    }
    let mut writes = BodyWrites::default();
    writes.visit_function_body(body);
    writes.finish(body_bindings)
}

#[derive(Default)]
struct BodyWrites {
    seen_decls: BTreeSet<String>,
    reassigned: BTreeSet<String>,
    mutated: BTreeSet<String>,
    call_args: BTreeSet<String>,
    aliases: Vec<(String, String)>,
}

impl BodyWrites {
    fn finish(mut self, body_bindings: &ExprMap<'_>) -> BTreeSet<String> {
        for name in self.call_args {
            if body_bindings.contains_key(name.as_str())
                && !is_stable_primitive(&name, body_bindings, &self.reassigned)
            {
                self.mutated.insert(name);
            }
        }
        loop {
            let before = self.mutated.len();
            for (alias, target) in &self.aliases {
                if self.mutated.contains(alias) || self.mutated.contains(target) {
                    self.mutated.insert(alias.clone());
                    self.mutated.insert(target.clone());
                }
            }
            if self.mutated.len() == before {
                break;
            }
        }
        let mut written = self.reassigned;
        written.extend(self.mutated);
        written
    }

    fn record_call_args<'a>(&mut self, args: &[oxc_ast::ast::Argument<'a>]) {
        for arg in args {
            if let Some(expr) = arg.as_expression() {
                if let Expression::Identifier(id) = unwrap_ts_wrappers(expr) {
                    self.call_args.insert(id.name.to_string());
                }
            }
        }
    }
}

impl<'a> Visit<'a> for BodyWrites {
    fn visit_variable_declarator(&mut self, declarator: &VariableDeclarator<'a>) {
        if let oxc_ast::ast::BindingPattern::BindingIdentifier(id) = &declarator.id {
            let name = id.name.to_string();
            if !self.seen_decls.insert(name.clone()) {
                self.reassigned.insert(name.clone());
            }
            if let Some(init) = &declarator.init {
                if let Expression::Identifier(src) = unwrap_ts_wrappers(init) {
                    self.aliases.push((name, src.name.to_string()));
                }
            }
        }
        walk::walk_variable_declarator(self, declarator);
    }

    fn visit_simple_assignment_target(&mut self, target: &SimpleAssignmentTarget<'a>) {
        match target {
            SimpleAssignmentTarget::AssignmentTargetIdentifier(id) => {
                self.reassigned.insert(id.name.to_string());
            }
            SimpleAssignmentTarget::StaticMemberExpression(member) => {
                if let Expression::Identifier(id) = unwrap_ts_wrappers(&member.object) {
                    self.mutated.insert(id.name.to_string());
                }
            }
            SimpleAssignmentTarget::ComputedMemberExpression(member) => {
                if let Expression::Identifier(id) = unwrap_ts_wrappers(&member.object) {
                    self.mutated.insert(id.name.to_string());
                }
            }
            _ => {}
        }
        walk::walk_simple_assignment_target(self, target);
    }

    fn visit_assignment_target_property_identifier(
        &mut self,
        property: &AssignmentTargetPropertyIdentifier<'a>,
    ) {
        self.reassigned.insert(property.binding.name.to_string());
    }

    fn visit_unary_expression(&mut self, expression: &UnaryExpression<'a>) {
        if expression.operator.is_delete() {
            if let Some(member) = expression.argument.get_member_expr() {
                if let Expression::Identifier(id) = unwrap_ts_wrappers(member.object()) {
                    self.mutated.insert(id.name.to_string());
                }
            }
        }
        walk::walk_unary_expression(self, expression);
    }

    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        self.record_call_args(&call.arguments);
        walk::walk_call_expression(self, call);
    }

    fn visit_new_expression(&mut self, call: &NewExpression<'a>) {
        self.record_call_args(&call.arguments);
        walk::walk_new_expression(self, call);
    }
}
