use super::effects::chain_has_effects;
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
    effects: bool,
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
        chains.effects |= chain_has_effects(spread);
    }
}

/// What a derived array shares with its roots, and why it is not closed.
pub(in super::super) struct Shared {
    /// (array, root) pairs: a write through the array reaches the root.
    pub pairs: Vec<(String, String)>,
    pub failure: Option<String>,
}

/// Roots a derived array shares objects with. A chain that cannot be evaluated
/// and has effects may write through its element, so it does not keep its roots
/// read-only and counts as sharing them.
pub(in super::super) fn shared_roots(
    array: &ArrayExpression<'_>,
    name: &str,
    all: &mut Vals,
    source: &str,
    safe: &mut crate::fx::FxHashSet<u32>,
    chains: Chains,
) -> Shared {
    let ctx = Ctx::new(all, source);
    let evaluated = array_values(array, &ctx);
    let mut shared = ctx.shared.get();
    let mut failure = None;
    match evaluated {
        Ok(values) => {
            all.insert(name.to_string(), values);
        }
        Err(why) => {
            // Evaluation stopped early, so it may have missed a returned element.
            failure = Some(why);
            shared = true;
            if chains.effects {
                chains.roots.iter().for_each(|(_, span)| {
                    safe.remove(span);
                });
            }
        }
    }
    let pairs = if shared {
        chains
            .roots
            .into_iter()
            .map(|(root, _)| (name.to_string(), root))
            .collect()
    } else {
        Vec::new()
    };
    Shared { pairs, failure }
}

pub(in super::super) fn has_call_spread(array: &ArrayExpression<'_>) -> bool {
    array.elements.iter().any(|element| {
        matches!(element, ArrayExpressionElement::SpreadElement(s)
            if matches!(unwrap_ts_wrappers(&s.argument), Expression::CallExpression(_)))
    })
}
