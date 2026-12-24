//! Publish one collected walk as this file's facts.
use super::super::{
    bindings, placeholders, scoped_bindings, walk, EmbeddedSqlFileFacts, EmbeddedSqlOptions, Path,
    PendingRelativeScope, Program,
};
use std::collections::HashSet;

pub(super) fn assemble(
    path: &Path,
    program: &Program<'_>,
    options: &EmbeddedSqlOptions,
    all_bindings: &HashSet<String>,
    executors: &scoped_bindings::ScopedExecutors,
    ratchet: bool,
    mut collected: walk::CollectedCalls,
) -> EmbeddedSqlFileFacts {
    let mut executor_bindings: Vec<String> = all_bindings
        .iter()
        .filter(|binding| binding.as_str() != bindings::MEMBER_QUERY_OPT_IN)
        .cloned()
        .collect();
    executor_bindings.sort();
    #[cfg(feature = "test-instrumentation")]
    let _ = collected.lock_summary_passes;
    let mut fragments = collected.fragments;
    for fragment in &mut fragments {
        if let Some(sql_text) = fragment.sql_text.take() {
            let (sql_text, positions) = placeholders::publish_placeholders_with_positions(sql_text);
            fragment.sql_text = Some(sql_text);
            fragment.recovered_placeholder_positions = positions;
        }
    }
    for fragments in collected.call_fragments.values_mut() {
        walk::call_fragments::publish_call_fragments(fragments);
    }
    walk::call_fragments::publish_call_fragments(&mut collected.param_append_fragments);
    walk::call_fragments::publish_call_fragments(&mut collected.runtime_loop_appends);
    let (matched_factory_names, matched_type_names) =
        scoped_bindings::matched_names(program, options);
    collected.typed.module = executors.parameters.module.clone();
    let executes = !collected.calls.is_empty() || !collected.pending_calls.is_empty();
    let object_starts = if executes {
        let executors = (collected.call_spans.iter())
            .chain(collected.pending_spans.values())
            .copied()
            .collect();
        super::super::object_starts::collect(program, &executors)
    } else {
        Default::default()
    };
    if options.track_explain_write_rollback {
        // The transaction flow has to see a `BEGIN` or a `ROLLBACK` in an object too.
        let pending = (collected.pending_calls.iter_mut())
            .filter_map(|call| Some((collected.pending_spans.get(&call.seq)?, &mut call.call)));
        let confirmed = collected.call_spans.iter().zip(&mut collected.calls);
        for (span, call) in confirmed.chain(pending) {
            if let Some(read) = object_starts.get(span).and_then(|start| start.read(call)) {
                *call = read;
            }
        }
    }
    EmbeddedSqlFileFacts {
        object_starts,
        lock_helper_summaries: collected.lock_helper_summaries,
        imported_lock_helpers: collected.imported_lock_helpers,
        inventory_helpers: collected.inventory_helpers,
        inventory_helper_invocations: collected.inventory_helper_invocations,
        inventory_helper_calls: Vec::new(),
        transaction_callbacks: collected.transaction_callbacks,
        matched_factory_names,
        matched_type_names,
        path: path.to_path_buf(),
        executor_bindings,
        calls: collected.calls,
        rust_sql_executions: Vec::new(),
        undeclared_executor_types: collected.undeclared_executor_types,
        call_spans: collected.call_spans,
        forwarded_sql_slots: collected.forwarded_sql_slots,
        exported_helpers: collected.exported_helpers,
        exported_programs: collected.exported_programs,
        silent_functions: collected.silent_functions,
        exported_constants: collected.exported_constants,
        exported_const_records: collected.exported_const_records,
        imported_record_escapes: collected.imported_record_escapes,
        pending_imported: collected.pending_imported,
        imported_call_lines: Default::default(),
        source_comment_spans: program
            .comments
            .iter()
            .map(|comment| (comment.span.start, comment.span.end))
            .collect(),
        rust: None,
        fragments,
        fragment_variants: collected.fragment_variants,
        fragment_sites: collected.fragment_sites,
        call_fragments: collected.call_fragments,
        runtime_loop_appends: collected.runtime_loop_appends,
        composed_builders: collected.composed_builders,
        param_append_fragments: collected.param_append_fragments,
        pending_relative: PendingRelativeScope {
            imports: None,
            typed: collected.typed,
            candidates: Vec::new(),
            spans: Vec::new(),
            export_trust: None,
            calls: std::mem::take(&mut collected.pending_calls),
            diagnostic_member_queries: collected.diagnostic_member_queries,
            confirmed_order: std::mem::take(&mut collected.confirmed_order),
            call_spans: collected.pending_spans,
        },
        unproven_member_queries: collected.unproven_member_queries,
        postgres_rule_ids: Vec::new(),
        record_unproven_spans: true,
        ratchet_unproven: ratchet.then(Vec::new),
        explain_write_rollback: Vec::new(),
    }
}
