use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{
    AssignmentExpression, AssignmentTarget, CallExpression, Expression, IdentifierReference,
    Program, SimpleAssignmentTarget, UnaryExpression, UnaryOperator, UpdateExpression,
};
use oxc_ast_visit::Visit;
use oxc_semantic::Scoping;
use std::collections::HashSet;

/// Module-scope names that are assigned to, or mutated through a member write
/// or an array-mutating call, anywhere in the module: export declarations,
/// initializers, nested blocks, conditionals, loops and function bodies.
/// Whether such code runs is undecidable, so any occurrence disqualifies the
/// binding. A parameter or block-local variable that only shares the spelling
/// of a module binding is a different symbol and does not count. A module
/// binding, or part of one, passed as a call argument does count, because the
/// callee may mutate it. `shared` is the subset whose write can reach values
/// shared with an array this binding was copied or derived from.
#[derive(Default)]
pub(super) struct Mutations {
    pub mutated: HashSet<String>,
    pub shared: HashSet<String>,
}

pub(super) fn mutated_names(program: &Program<'_>, scoping: &Scoping) -> Mutations {
    let mut scan = Scan {
        scoping,
        mutations: Mutations::default(),
    };
    scan.visit_program(program);
    scan.mutations
}

struct Scan<'s> {
    scoping: &'s Scoping,
    mutations: Mutations,
}

impl Scan<'_> {
    fn note(&mut self, target: Option<(&IdentifierReference<'_>, usize)>, shared: bool) {
        let Some((identifier, _)) = target else {
            return;
        };
        let reference = self.scoping.get_reference(identifier.reference_id());
        let at_module_scope = reference
            .symbol_id()
            .is_some_and(|symbol| self.scoping.symbol_scope_id(symbol) == self.scoping.root_scope_id());
        if at_module_scope {
            let name = identifier.name.to_string();
            self.mutations.mutated.insert(name.clone());
            if shared {
                self.mutations.shared.insert(name);
            }
        }
    }
}

impl<'a> Visit<'a> for Scan<'_> {
    fn visit_assignment_expression(&mut self, expr: &AssignmentExpression<'a>) {
        let target = target(&expr.left);
        let shared = target.is_some_and(|(_, depth)| depth > 1);
        self.note(target, shared);
        oxc_ast_visit::walk::walk_assignment_expression(self, expr);
    }

    fn visit_update_expression(&mut self, expr: &UpdateExpression<'a>) {
        let target = simple_target(&expr.argument);
        let shared = target.is_some_and(|(_, depth)| depth > 1);
        self.note(target, shared);
        oxc_ast_visit::walk::walk_update_expression(self, expr);
    }

    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        let receiver = call_receiver(call);
        let shared = receiver.is_some_and(|(_, depth)| depth > 0);
        self.note(receiver, shared);
        // A callee can mutate a row or array it is handed, and tracing it is
        // out of scope, so part of a module binding passed as an argument is
        // not provably static. Even the root array carries its rows with it.
        for argument in &call.arguments {
            self.note(
                argument
                    .as_expression()
                    .and_then(|expression| target_identifier(expression, 0)),
                true,
            );
        }
        oxc_ast_visit::walk::walk_call_expression(self, call);
    }

    fn visit_unary_expression(&mut self, expr: &UnaryExpression<'a>) {
        if expr.operator == UnaryOperator::Delete {
            let target = target_identifier(&expr.argument, 0);
            let shared = target.is_some_and(|(_, depth)| depth > 1);
            self.note(target, shared);
        }
        oxc_ast_visit::walk::walk_unary_expression(self, expr);
    }
}

fn target<'a, 'b>(
    target: &'b AssignmentTarget<'a>,
) -> Option<(&'b IdentifierReference<'a>, usize)> {
    match target {
        AssignmentTarget::AssignmentTargetIdentifier(identifier) => Some((identifier, 0)),
        AssignmentTarget::ComputedMemberExpression(member) => {
            target_identifier(&member.object, 1)
        }
        AssignmentTarget::StaticMemberExpression(member) => target_identifier(&member.object, 1),
        _ => None,
    }
}

fn simple_target<'a, 'b>(
    target: &'b SimpleAssignmentTarget<'a>,
) -> Option<(&'b IdentifierReference<'a>, usize)> {
    match target {
        SimpleAssignmentTarget::AssignmentTargetIdentifier(identifier) => Some((identifier, 0)),
        SimpleAssignmentTarget::ComputedMemberExpression(member) => {
            target_identifier(&member.object, 1)
        }
        SimpleAssignmentTarget::StaticMemberExpression(member) => {
            target_identifier(&member.object, 1)
        }
        _ => None,
    }
}

fn call_receiver<'a, 'b>(
    call: &'b CallExpression<'a>,
) -> Option<(&'b IdentifierReference<'a>, usize)> {
    match &call.callee {
        Expression::StaticMemberExpression(member) => mutating_member(member.property.name.as_str())
            .then(|| target_identifier(&member.object, 0))
            .flatten(),
        Expression::ComputedMemberExpression(member) => {
            let possibly_mutating = crate::ast::computed_property_name(member)
                .is_none_or(|name| mutating_member(name.as_ref()));
            possibly_mutating
                .then(|| target_identifier(&member.object, 0))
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

/// The root binding written through a member chain, with `depth` counting the
/// member reads already outside that root. Depth one replaces a copy's own slot;
/// deeper writes reach an object or array the slot shares with its source.
fn target_identifier<'a, 'b>(
    expr: &'b Expression<'a>,
    depth: usize,
) -> Option<(&'b IdentifierReference<'a>, usize)> {
    match unwrap_ts_wrappers(expr) {
        Expression::Identifier(identifier) => Some((identifier, depth)),
        Expression::StaticMemberExpression(member) => target_identifier(&member.object, depth + 1),
        Expression::ComputedMemberExpression(member) => {
            target_identifier(&member.object, depth + 1)
        }
        _ => None,
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
#[path = "mutation_tests.rs"]
mod tests;
