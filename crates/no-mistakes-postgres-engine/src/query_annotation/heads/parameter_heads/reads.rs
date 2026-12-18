//! Index every executor-site read of a function parameter.
use super::super::{bindings::Bindings, syntax::Syntax, Span};
use crate::fx::{FxHashMap, FxHashSet};

pub(super) fn executor_parameter_reads(
    syntax: &Syntax,
    bindings: &Bindings<'_>,
    executors: &FxHashSet<Span>,
) -> FxHashMap<usize, FxHashMap<Span, Span>> {
    let mut result = FxHashMap::default();
    for call in syntax
        .calls
        .iter()
        .filter(|call| executors.contains(&call.span))
    {
        let super::super::syntax::Head::Reference(reference) =
            syntax.effective_head(call, executors)
        else {
            continue;
        };
        if let Some(owner) = bindings.owner(reference) {
            result
                .entry(owner.id)
                .or_insert_with(FxHashMap::default)
                .insert(reference, call.span);
        }
    }
    result
}
