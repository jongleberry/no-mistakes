use oxc_ast::ast::{
    AssignmentExpression, AssignmentTarget, CallExpression, Expression, IdentifierReference,
    Program, SimpleAssignmentTarget, UnaryExpression, UnaryOperator, UpdateExpression,
};
use oxc_ast_visit::Visit;
use oxc_semantic::Scoping;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use std::collections::HashSet;

/// Module-scope names that are assigned to, or mutated through a member write
/// or an array-mutating call, anywhere in the module: export declarations,
/// initializers, nested blocks, conditionals, loops and function bodies.
/// Whether such code runs is undecidable, so any occurrence disqualifies the
/// binding. A parameter or block-local variable that only shares the spelling
/// of a module binding is a different symbol and does not count. A module
/// binding, or part of one, passed as a call argument does count, because the
/// callee may mutate it.
pub(super) fn mutated_names(program: &Program<'_>, scoping: &Scoping) -> HashSet<String> {
    let mut scan = Scan {
        scoping,
        names: HashSet::new(),
    };
    scan.visit_program(program);
    scan.names
}

struct Scan<'s> {
    scoping: &'s Scoping,
    names: HashSet<String>,
}

impl Scan<'_> {
    fn note(&mut self, identifier: Option<&IdentifierReference<'_>>) {
        let Some(identifier) = identifier else {
            return;
        };
        let reference = self.scoping.get_reference(identifier.reference_id());
        let at_module_scope = reference
            .symbol_id()
            .is_some_and(|symbol| self.scoping.symbol_scope_id(symbol) == self.scoping.root_scope_id());
        if at_module_scope {
            self.names.insert(identifier.name.to_string());
        }
    }
}

impl<'a> Visit<'a> for Scan<'_> {
    fn visit_assignment_expression(&mut self, expr: &AssignmentExpression<'a>) {
        self.note(target(&expr.left));
        oxc_ast_visit::walk::walk_assignment_expression(self, expr);
    }

    fn visit_update_expression(&mut self, expr: &UpdateExpression<'a>) {
        self.note(simple_target(&expr.argument));
        oxc_ast_visit::walk::walk_update_expression(self, expr);
    }

    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        self.note(call_receiver(call));
        // A callee can mutate a row or array it is handed, and tracing it is
        // out of scope, so part of a module binding passed as an argument is
        // not provably static.
        for argument in &call.arguments {
            self.note(argument.as_expression().and_then(target_identifier));
        }
        oxc_ast_visit::walk::walk_call_expression(self, call);
    }

    fn visit_unary_expression(&mut self, expr: &UnaryExpression<'a>) {
        if expr.operator == UnaryOperator::Delete {
            self.note(target_identifier(&expr.argument));
        }
        oxc_ast_visit::walk::walk_unary_expression(self, expr);
    }
}

fn target<'a, 'b>(target: &'b AssignmentTarget<'a>) -> Option<&'b IdentifierReference<'a>> {
    match target {
        AssignmentTarget::AssignmentTargetIdentifier(identifier) => Some(identifier),
        AssignmentTarget::ComputedMemberExpression(member) => target_identifier(&member.object),
        AssignmentTarget::StaticMemberExpression(member) => target_identifier(&member.object),
        _ => None,
    }
}

fn simple_target<'a, 'b>(
    target: &'b SimpleAssignmentTarget<'a>,
) -> Option<&'b IdentifierReference<'a>> {
    match target {
        SimpleAssignmentTarget::AssignmentTargetIdentifier(identifier) => Some(identifier),
        SimpleAssignmentTarget::ComputedMemberExpression(member) => target_identifier(&member.object),
        SimpleAssignmentTarget::StaticMemberExpression(member) => target_identifier(&member.object),
        _ => None,
    }
}

fn call_receiver<'a, 'b>(call: &'b CallExpression<'a>) -> Option<&'b IdentifierReference<'a>> {
    match &call.callee {
        Expression::StaticMemberExpression(member) => mutating_member(member.property.name.as_str())
            .then(|| target_identifier(&member.object))
            .flatten(),
        Expression::ComputedMemberExpression(member) => {
            let possibly_mutating = crate::ast::computed_property_name(member)
                .is_none_or(|name| mutating_member(name.as_ref()));
            possibly_mutating
                .then(|| target_identifier(&member.object))
                .flatten()
        }
        _ => None,
    }
}

fn mutating_member(name: &str) -> bool {
    matches!(
        name,
        "copyWithin" | "fill" | "pop" | "push" | "reverse" | "shift" | "sort" | "splice" | "unshift"
    )
}

/// The root binding written through a member chain. Unlike a call argument,
/// this is certainly a write to the root object's graph, however deep the
/// member access is.
fn target_identifier<'a, 'b>(expr: &'b Expression<'a>) -> Option<&'b IdentifierReference<'a>> {
    match unwrap_ts_wrappers(expr) {
        Expression::Identifier(identifier) => Some(identifier),
        Expression::StaticMemberExpression(member) => target_identifier(&member.object),
        Expression::ComputedMemberExpression(member) => target_identifier(&member.object),
        _ => None,
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
#[path = "mutation_tests.rs"]
mod tests;
