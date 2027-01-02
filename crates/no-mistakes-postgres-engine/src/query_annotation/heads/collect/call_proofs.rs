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

/// Name only an identifier or its static text field. Never echo SQL literals,
/// bind values or an entire expression into the advisory.
pub(super) fn arguments(
    syntax: &Syntax,
    executors: &FxHashSet<Span>,
    pending: &FxHashSet<Span>,
    source: &str,
) -> BTreeMap<Span, String> {
    syntax
        .calls
        .iter()
        .filter(|call| executors.contains(&call.span) || pending.contains(&call.span))
        .filter_map(|call| {
            if let Some(&(start, end)) = syntax.apply_arguments.get(&call.span) {
                let name = source.get(start as usize..end as usize)?;
                return Some((call.span, format!("{name}[0]")));
            }
            let head = syntax.effective_head(call, executors);
            let (start, end) = head.reference()?;
            let name = source.get(start as usize..end as usize)?;
            let name = if matches!(head, super::syntax::Head::FieldReference(_)) {
                format!("{name}.text")
            } else {
                name.to_owned()
            };
            Some((call.span, name))
        })
        .collect()
}
