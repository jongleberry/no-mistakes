use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{
    AssignmentTarget, CallExpression, Expression, IdentifierReference, SimpleAssignmentTarget,
};

pub(super) fn target<'a, 'b>(
    target: &'b AssignmentTarget<'a>,
) -> Option<(&'b IdentifierReference<'a>, usize)> {
    match target {
        AssignmentTarget::AssignmentTargetIdentifier(identifier) => Some((identifier, 0)),
        AssignmentTarget::ComputedMemberExpression(member) => target_identifier(&member.object, 1),
        AssignmentTarget::StaticMemberExpression(member) => target_identifier(&member.object, 1),
        _ => None,
    }
}

pub(super) fn simple_target<'a, 'b>(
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

pub(super) fn call_receiver<'a, 'b>(
    call: &'b CallExpression<'a>,
) -> Option<(&'b IdentifierReference<'a>, usize)> {
    match unwrap_ts_wrappers(&call.callee) {
        Expression::StaticMemberExpression(member) => {
            mutating_member(member.property.name.as_str())
                .then(|| target_identifier(&member.object, 0))
                .flatten()
        }
        Expression::ComputedMemberExpression(member) => {
            let possibly_mutating = no_mistakes_core::ast::computed_property_name(member)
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
        "copyWithin"
            | "fill"
            | "pop"
            | "push"
            | "reverse"
            | "shift"
            | "sort"
            | "splice"
            | "unshift"
    )
}

/// The root binding written through a member chain, with `depth` counting the
/// member reads already outside that root. Depth one replaces a copy's own slot;
/// deeper writes reach an object or array the slot shares with its source.
pub(super) fn target_identifier<'a, 'b>(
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

/// The root binding of a static member-call chain, if it starts from one.
/// Copying and in-place array methods both carry the root's row objects into
/// their result, so the chain is walked through any static member call, and a
/// nested array reached by member reads still belongs to its root binding.
pub(super) fn chain_root<'a, 'b>(expr: &'b Expression<'a>) -> Option<&'b IdentifierReference<'a>> {
    match unwrap_ts_wrappers(expr) {
        Expression::Identifier(identifier) => Some(identifier),
        Expression::CallExpression(call) => {
            let Expression::StaticMemberExpression(member) = unwrap_ts_wrappers(&call.callee)
            else {
                return None;
            };
            chain_root(&member.object)
        }
        _ => target_identifier(expr, 0).map(|(root, _)| root),
    }
}
