//! Keep the object queries that still hold what the walk read.
use super::super::object_queries::{collect_uses, Held};
use super::super::{walk, EmbeddedSqlOptions};
use oxc_ast::ast::Program;

pub(super) fn settle(
    program: &Program<'_>,
    options: &EmbeddedSqlOptions,
    collected: &mut walk::CollectedCalls,
) {
    let queries = &mut collected.object_queries;
    if queries.values().any(|query| query.named) {
        let executors = (queries.iter())
            .map(|(span, query)| (*span, query.sql_index))
            .collect();
        let uses = collect_uses(program, &executors);
        queries.retain(|span, query| {
            let held = uses.get(span);
            query.start_only = held == Some(&Held::Start);
            !query.named || held.is_some()
        });
    }
    for arm in queries.values_mut().flat_map(|query| &mut query.arms) {
        walk::call_fragments::publish_call_fragments(&mut arm.fragments);
    }
    if !options.track_explain_write_rollback {
        return;
    }
    // The transaction flow has to see a `BEGIN` or a `ROLLBACK` in an object too.
    let pending = (collected.pending_calls.iter_mut())
        .filter_map(|call| Some((collected.pending_spans.get(&call.seq)?, &mut call.call)));
    let confirmed = collected.call_spans.iter().zip(&mut collected.calls);
    // Named calls keep the recovered text private until their export is proven.
    let named = collected
        .typed
        .named_calls
        .values_mut()
        .map(|(span, call)| (&*span, call));
    for (span, call) in confirmed.chain(pending).chain(named) {
        let Some(query) = queries.get_mut(span) else {
            continue;
        };
        if let Some((read, fragments)) = query.read(call) {
            query.applied = true;
            *call = read;
            if !fragments.is_empty() {
                collected.call_fragments.insert(*span, fragments);
            }
        }
    }
}
