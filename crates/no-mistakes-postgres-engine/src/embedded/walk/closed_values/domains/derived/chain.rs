use super::effects::{chain_has_effects, chain_reaches_receiver, COPYING, IN_PLACE};
use no_mistakes_ts_facts::derived_arrays::{array_values_by_element, Ctx, Val, Vals};
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{ArrayExpression, ArrayExpressionElement, Expression};

/// The root array of a chain of `.map`, `.flatMap`, `.filter`, `.slice` and
/// `.concat` calls. Each makes a new array, so none writes to the root. A
/// no-argument `.sort()` or `.reverse()` is also a link, but only on such a
/// copy. Any other method (`fill`, `splice`, a sort of the root itself) may
/// write to the root, so it is not a chain.
fn chain_root<'a>(spread: &'a Expression<'a>) -> Option<&'a oxc_ast::ast::IdentifierReference<'a>> {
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

/// The array a chain starts from: a bare name, or the root of a chain of
/// copying calls.
pub(in super::super) fn chain_root_name<'a>(expr: &'a Expression<'a>) -> Option<&'a str> {
    match unwrap_ts_wrappers(expr) {
        Expression::Identifier(id) => Some(id.name.as_str()),
        other => chain_root(other).map(|id| id.name.as_str()),
    }
}

/// Where the root of a `list.map(pure).join('sep')` read starts.
pub(in super::super) fn join_root_start(call: &oxc_ast::ast::CallExpression<'_>) -> Option<u32> {
    join_root(call).map(|root| root.span.start)
}

/// The root of `list.map(pure).join('sep')`: the chain only reads its root and
/// builds a string, so a join over a chain with no effects keeps the root safe.
pub(in super::super) fn join_root<'a>(
    call: &'a oxc_ast::ast::CallExpression<'a>,
) -> Option<&'a oxc_ast::ast::IdentifierReference<'a>> {
    let Expression::StaticMemberExpression(member) = unwrap_ts_wrappers(&call.callee) else {
        return None;
    };
    if member.property.name != "join"
        || !matches!(
            call.arguments.as_slice(),
            [oxc_ast::ast::Argument::StringLiteral(_)]
        )
    {
        return None;
    }
    match unwrap_ts_wrappers(&member.object) {
        Expression::Identifier(id) => Some(id),
        receiver => chain_root(receiver).filter(|_| !chain_has_effects(receiver)),
    }
}

/// One chain an array spreads: its root, the element it is, and whether a
/// callback in it can write.
struct Chain {
    root: String,
    span: u32,
    element: usize,
    effects: bool,
    /// A callback is handed the root array itself, so it can write to it.
    receiver: bool,
}

/// The chains one array spreads, noted while its elements are scanned.
#[derive(Default)]
pub(in super::super) struct Chains(Vec<Chain>);

/// Mark a chain's root as read. The mark is revoked if the chain is rejected.
pub(in super::super) fn note_spread(
    spread: &Expression<'_>,
    element: usize,
    safe: &mut crate::fx::FxHashSet<u32>,
    chains: &mut Chains,
) {
    if let Some(root) = chain_root(spread) {
        safe.insert(root.span.start);
        chains.0.push(Chain {
            root: root.name.to_string(),
            span: root.span.start,
            element,
            effects: chain_has_effects(spread),
            receiver: chain_reaches_receiver(spread),
        });
    }
}

/// What a derived array shares with its roots, and why it is not closed.
pub(in super::super) struct Shared {
    /// (array, root) pairs: a write through the array reaches the root.
    pub pairs: Vec<(String, String)>,
    pub failure: Option<String>,
}

/// A root that holds only strings has no object to share or to write through.
pub(in super::super) fn only_strings(all: &Vals, root: &str) -> bool {
    all.get(root)
        .is_some_and(|values| values.iter().all(|value| matches!(value, Val::Str(_))))
}

/// Roots a derived array shares objects with, one decision per spread. A
/// spread that cannot be evaluated may have missed a returned element, so it
/// counts as sharing its root. If it also has effects, it may write through its
/// element, so it does not keep that root read-only.
pub(in super::super) fn shared_roots(
    array: &ArrayExpression<'_>,
    name: &str,
    all: &mut Vals,
    consts: super::super::arrays::consts::Consts<'_>,
    source: &str,
    safe: &mut crate::fx::FxHashSet<u32>,
    chains: Chains,
) -> Shared {
    let ctx = Ctx::new(all, source)
        .with_const_strings(consts.strings)
        .with_import_names(consts.imports);
    let mut shares = Vec::new();
    let evaluated = array_values_by_element(array, &ctx, &mut shares);
    let had_opaque = ctx.had_opaque();
    let mut pairs = Vec::new();
    let mut revoked = false;
    for chain in chains.0 {
        let revoke = (evaluated.is_err() || had_opaque) && chain.effects;
        if only_strings(all, &chain.root) {
            // Strings hold nothing to write through, but a callback that is
            // handed the array can still replace them.
            if revoke && chain.receiver {
                safe.remove(&chain.span);
                revoked = true;
            }
            continue;
        }
        if revoke {
            safe.remove(&chain.span);
            revoked = true;
        }
        // An element that was never reached may share too.
        if shares.get(chain.element).copied().unwrap_or(true) {
            pairs.push((name.to_string(), chain.root));
        }
    }
    let failure = match evaluated {
        Ok(values) => {
            let why = revoked.then(|| first_opaque(&values)).flatten();
            all.insert(name.to_string(), values);
            why
        }
        Err(why) => Some(why),
    };
    Shared { pairs, failure }
}

fn first_opaque(values: &[Val]) -> Option<String> {
    for value in values {
        if let Val::Obj(fields) = value {
            for (_, field) in fields {
                if let Val::Opaque(why) = field {
                    return Some(why.clone());
                }
            }
        }
    }
    None
}

pub(in super::super) fn has_call_spread(array: &ArrayExpression<'_>) -> bool {
    array.elements.iter().any(|element| {
        matches!(element, ArrayExpressionElement::SpreadElement(s)
            if matches!(unwrap_ts_wrappers(&s.argument), Expression::CallExpression(_)))
    })
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
#[path = "chain_tests.rs"]
mod tests;
