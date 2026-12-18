use super::{array_values, unwrap_ts_wrappers, Ctx, Vals};
use oxc_ast::ast::{ArrayExpression, ArrayExpressionElement, Expression};

/// The root array of a `.map`, `.flatMap` or `.filter` chain. Any other method
/// (`fill`, `sort`, `splice`) may write to the root, so it is not a chain.
pub(in super::super) fn chain_root<'a>(
    spread: &'a Expression<'a>,
) -> Option<&'a oxc_ast::ast::IdentifierReference<'a>> {
    let mut current = unwrap_ts_wrappers(spread);
    if !matches!(current, Expression::CallExpression(_)) {
        return None;
    }
    while let Expression::CallExpression(call) = current {
        let Expression::StaticMemberExpression(member) = unwrap_ts_wrappers(&call.callee) else {
            return None;
        };
        if !matches!(member.property.name.as_str(), "map" | "flatMap" | "filter") {
            return None;
        }
        current = unwrap_ts_wrappers(&member.object);
    }
    match current {
        Expression::Identifier(id) => Some(id),
        _ => None,
    }
}

/// The chains one array spreads, noted while its elements are scanned.
#[derive(Default)]
pub(in super::super) struct Chains {
    roots: Vec<(String, u32)>,
}

/// Mark a chain's root as read. The mark is revoked if the chain is rejected.
pub(in super::super) fn note_spread(
    spread: &Expression<'_>,
    safe: &mut crate::fx::FxHashSet<u32>,
    chains: &mut Chains,
) {
    if let Some(root) = chain_root(spread) {
        safe.insert(root.span.start);
        chains.roots.push((root.name.to_string(), root.span.start));
    }
}

/// Roots a derived array shares objects with, so a write through the copy
/// reaches them. A chain that cannot be evaluated may write through its
/// element, so it neither keeps its roots read-only nor stays unshared.
pub(in super::super) fn shared_roots(
    array: &ArrayExpression<'_>,
    name: &str,
    all: &mut Vals,
    source: &str,
    safe: &mut crate::fx::FxHashSet<u32>,
    chains: Chains,
) -> Vec<(String, String)> {
    let ctx = Ctx::new(all, source);
    let values = array_values(array, &ctx).ok();
    let shared = ctx.shared.get() || values.is_none();
    match values {
        Some(values) => {
            all.insert(name.to_string(), values);
        }
        None => chains.roots.iter().for_each(|(_, span)| {
            safe.remove(span);
        }),
    }
    if !shared {
        return Vec::new();
    }
    chains
        .roots
        .into_iter()
        .map(|(root, _)| (name.to_string(), root))
        .collect()
}

pub(in super::super) fn has_call_spread(array: &ArrayExpression<'_>) -> bool {
    array.elements.iter().any(|element| {
        matches!(element, ArrayExpressionElement::SpreadElement(s)
            if matches!(unwrap_ts_wrappers(&s.argument), Expression::CallExpression(_)))
    })
}
