use super::{bindings::Bindings, helper_heads, syntax::Syntax, HeadProof, Span};
use crate::fx::FxHashSet;
use std::collections::BTreeMap;

pub(super) fn proofs(
    syntax: &Syntax,
    bindings: &Bindings<'_>,
    candidates: &FxHashSet<Span>,
    include_all_calls: bool,
) -> BTreeMap<Span, HeadProof> {
    syntax
        .calls
        .iter()
        .filter(|call| include_all_calls || candidates.contains(&call.span))
        .map(|call| {
            let head = syntax.effective_head(call, candidates);
            (
                call.span,
                include_all_calls
                    .then(|| helper_heads::proof(syntax, bindings, call.span))
                    .flatten()
                    .unwrap_or_else(|| bindings.proof(head, call.span)),
            )
        })
        .collect()
}
