//! What a chain of array calls, or the join at its end, starts from.
use super::effects::{chain_has_effects, COPYING, IN_PLACE};
use no_mistakes_ts_facts::derived_arrays::object_read;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{Argument, CallExpression, Expression, IdentifierReference};

/// The root array of a chain of `.map`, `.flatMap`, `.filter`, `.slice` and
/// `.concat` calls. Each makes a new array, so none writes to the root. A
/// no-argument `.sort()` or `.reverse()` is also a link, but only on such a
/// copy. Any other method (`fill`, `splice`, a sort of the root itself) may
/// write to the root, so it is not a chain.
pub(in super::super) fn chain_root<'a>(
    spread: &'a Expression<'a>,
) -> Option<&'a IdentifierReference<'a>> {
    let mut current = unwrap_ts_wrappers(spread);
    if !matches!(current, Expression::CallExpression(_)) {
        return None;
    }
    // Set while an in-place link waits for a copying link below it.
    let mut needs_copy = false;
    while let Expression::CallExpression(call) = current {
        let Expression::StaticMemberExpression(member) = unwrap_ts_wrappers(&call.callee) else {
            return None;
        };
        let method = member.property.name.as_str();
        if COPYING.contains(&method) {
            needs_copy = false;
        } else if IN_PLACE.contains(&method) && call.arguments.is_empty() {
            needs_copy = true;
        } else {
            return None;
        }
        current = unwrap_ts_wrappers(&member.object);
    }
    match current {
        Expression::Identifier(id) if !needs_copy => Some(id),
        _ => None,
    }
}

/// What a closed chain starts from.
pub(in super::super) enum Root<'a> {
    Name(&'a IdentifierReference<'a>),
    /// `Object.keys({..})`: the object is written in place.
    Literal,
}

/// The start of a chain: a bare name, the root of a chain of copying calls, or
/// the object whose keys or values the chain reads.
pub(in super::super) fn root<'a>(expr: &'a Expression<'a>) -> Option<Root<'a>> {
    match unwrap_ts_wrappers(expr) {
        Expression::Identifier(id) => Some(Root::Name(id)),
        other => chain_root(other)
            .map(Root::Name)
            .or_else(|| object_root(other)),
    }
}

/// The object of `Object.keys(o)` or `Object.values(o)` below any copying
/// links. The list is new, so no link reaches the object through it.
fn object_root<'a>(expr: &'a Expression<'a>) -> Option<Root<'a>> {
    let Expression::CallExpression(call) = unwrap_ts_wrappers(expr) else {
        return None;
    };
    if let Some((_, argument)) = object_read(call) {
        return match argument? {
            Expression::Identifier(id) => Some(Root::Name(id)),
            Expression::ObjectExpression(_) => Some(Root::Literal),
            _ => None,
        };
    }
    match unwrap_ts_wrappers(&call.callee) {
        Expression::StaticMemberExpression(member)
            if COPYING.contains(&member.property.name.as_str()) =>
        {
            object_root(&member.object)
        }
        _ => None,
    }
}

/// The object whose keys or values `call` joins, when no callback on the way
/// has effects.
pub(in super::super) fn joined_object<'a>(
    call: &'a CallExpression<'a>,
) -> Option<&'a IdentifierReference<'a>> {
    let receiver = join_receiver(call)?;
    match object_root(receiver)? {
        Root::Name(id) if !chain_has_effects(receiver) => Some(id),
        _ => None,
    }
}

/// Where the root of a `list.map(pure).join('sep')` read starts.
pub(in super::super) fn join_root_start(call: &CallExpression<'_>) -> Option<u32> {
    join_root(call).map(|root| root.span.start)
}

/// The root of `list.map(pure).join('sep')`: the chain only reads its root and
/// builds a string, so a join over a chain with no effects keeps the root safe.
pub(in super::super) fn join_root<'a>(
    call: &'a CallExpression<'a>,
) -> Option<&'a IdentifierReference<'a>> {
    match join_receiver(call)? {
        Expression::Identifier(id) => Some(id),
        receiver => chain_root(receiver).filter(|_| !chain_has_effects(receiver)),
    }
}

pub(in super::super) fn join_receiver<'a>(
    call: &'a CallExpression<'a>,
) -> Option<&'a Expression<'a>> {
    let Expression::StaticMemberExpression(member) = unwrap_ts_wrappers(&call.callee) else {
        return None;
    };
    let literal = matches!(call.arguments.as_slice(), [Argument::StringLiteral(_)]);
    (literal && member.property.name == "join").then(|| unwrap_ts_wrappers(&member.object))
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
#[path = "root_tests.rs"]
mod tests;
