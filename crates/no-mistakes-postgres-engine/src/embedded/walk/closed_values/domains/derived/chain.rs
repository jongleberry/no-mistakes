use super::{aliases_root, array_values, unwrap_ts_wrappers, Ctx, Val, Vals};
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
    roots: Vec<String>,
    keeps: bool,
}

/// Mark a chain's root as read, and note whether the chain can hold its objects.
pub(in super::super) fn note_spread(
    spread: &Expression<'_>,
    safe: &mut crate::fx::FxHashSet<u32>,
    chains: &mut Chains,
) {
    if let Some(root) = chain_root(spread) {
        safe.insert(root.span.start);
        chains.roots.push(root.name.to_string());
        chains.keeps |= aliases_root(spread);
    }
}

/// Roots a derived array shares objects with, so a write through the copy
/// reaches them. Callbacks that only build scalars share nothing.
pub(in super::super) fn shared_roots(
    array: &ArrayExpression<'_>,
    name: &str,
    all: &mut Vals,
    source: &str,
    chains: Chains,
) -> Vec<(String, String)> {
    let values = array_values(array, &Ctx { vals: all, source }).ok();
    let shared = chains.keeps || values.as_ref().is_none_or(|v| v.iter().any(nested));
    if let Some(values) = values {
        all.insert(name.to_string(), values);
    }
    if !shared {
        return Vec::new();
    }
    chains
        .roots
        .into_iter()
        .map(|root| (name.to_string(), root))
        .collect()
}

fn nested(value: &Val) -> bool {
    match value {
        Val::Obj(fields) => fields
            .iter()
            .any(|(_, v)| matches!(v, Val::Obj(_) | Val::Arr(_))),
        Val::Arr(_) => true,
        _ => false,
    }
}

pub(in super::super) fn has_call_spread(array: &ArrayExpression<'_>) -> bool {
    array.elements.iter().any(|element| {
        matches!(element, ArrayExpressionElement::SpreadElement(s)
            if matches!(unwrap_ts_wrappers(&s.argument), Expression::CallExpression(_)))
    })
}
