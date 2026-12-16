//! Interpolations of an executor call that are candidate identifier sources.
use super::bindings::Bindings;
use super::{
    binding_tag, classification::IdentifierUse, classification_calls, classify_value, contains,
    text_tag, Provenance,
};
use crate::sql_cross_file::prepared::Facts;
use crate::sql_cross_file::prepared::Graph;
use crate::sql_cross_file::{walk_expression, SqlCall};
use std::collections::BTreeSet;

pub fn interpolations(
    graph: &dyn Graph,
    facts: &dyn Facts,
    call: &SqlCall<'_>,
    bindings: &Bindings<'_>,
) -> BTreeSet<Provenance> {
    let mut out = BTreeSet::new();
    let Some(ts) = facts.get_ts_facts(&call.file) else {
        return out;
    };
    let calls = &ts.value_flow.calls;
    let mut binds: Vec<_> = binding_tag::bind_spans(bindings, &call.file, calls)
        .into_iter()
        .filter(|span| contains(call.span, *span))
        .collect();
    for value_call in calls
        .iter()
        .filter(|value| contains(call.span, (value.offset, value.end)))
    {
        for argument in value_call.arguments.iter() {
            walk_expression(argument, &mut |value| {
                if let Some(span) = text_tag::projection_span(bindings, &call.file, value) {
                    binds.push(span);
                }
            });
        }
    }
    for value_call in calls {
        let span = (value_call.offset, value_call.end);
        if !contains(call.span, span) || binds.iter().any(|bind| contains(*bind, span)) {
            continue;
        }
        if span == call.span {
            let tagged = value_call.arguments.first().is_some_and(|first| {
                binding_tag::leads_with_bind_tag(bindings, &call.file, calls, first)
            });
            for argument in value_call
                .arguments
                .iter()
                .take(if tagged { 1 } else { usize::MAX })
            {
                classify_value(graph, facts, &call.file, argument, &mut out, bindings);
            }
            continue;
        }
        classification_calls::with_context(
            graph,
            facts,
            &call.file,
            value_call,
            &mut out,
            bindings,
            IdentifierUse::Value,
        );
    }
    out
}

#[cfg(test)]
#[path = "interpolations_tests.rs"]
mod tests;
