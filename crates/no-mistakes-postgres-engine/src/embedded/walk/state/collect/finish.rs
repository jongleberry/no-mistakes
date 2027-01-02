//! The passes that run once the walk is done, and what the walk collected.
use super::super::{collected::with_wrappers, CollectedCalls, ScopeVisitor};

pub(super) fn finish(mut visitor: ScopeVisitor<'_>) -> CollectedCalls {
    visitor.flush_plain_returns();
    if visitor.executor_options.track_transaction_helpers {
        visitor.finish_transaction_helper_facts();
    }
    visitor.downgrade_escaped_member_calls();
    if !visitor.head_calls_only {
        visitor.finish_const_splices();
    }
    visitor.finish_executor_references();
    visitor.discard_forwarded_obligations();
    super::super::super::observability::record(&visitor.calls);
    if visitor.executor_options.track_transaction_helpers {
        visitor.finish_transaction_isolation();
    }
    let pending_imported = super::super::collected::finalize_pending(&mut visitor);
    let lock_helper_summaries = if visitor.executor_options.track_transaction_helpers {
        visitor.lock_helper_summaries()
    } else {
        Default::default()
    };
    let lists = std::mem::take(&mut visitor.arrays.lists);
    visitor.inventory_helpers.release_walk_state();
    if visitor.member_query_proof.has_calls_or_captures() {
        if let Some(signals) = visitor.reuse_signals {
            signals.saw_member_call_or_capture.set(true);
        }
    }
    CollectedCalls {
        #[cfg(feature = "test-instrumentation")]
        lock_summary_passes: visitor.lock_summary_passes,
        lock_helper_summaries,
        imported_lock_helpers: visitor.imported_lock_helpers,
        inventory_helpers: visitor.inventory_helpers,
        inventory_helper_invocations: visitor.inventory_helper_invocations,
        typed: with_wrappers(
            visitor.member_query_proof.typed,
            &visitor.functions,
            visitor.scoped,
        ),
        transaction_callbacks: visitor.member_query_proof.transaction_callbacks,
        undeclared_executor_types: visitor.undeclared_executor_types,
        calls: visitor.calls,
        object_queries: visitor.object_queries,
        query_starts: visitor.query_starts.calls,
        call_spans: visitor.call_spans,
        exported_helpers: visitor.functions.exported_helpers(),
        exported_programs: visitor.functions.take_programs(lists),
        silent_functions: visitor.functions.take_silent(),
        function_return_fragments: visitor.function_return_fragments,
        exported_constants: visitor.exported_constants,
        exported_const_records: visitor.exported_const_records,
        imported_record_escapes: visitor.imported_record_escapes.into_iter().collect(),
        static_fragments: visitor.fragment_uses.finish(),
        pending_imported,
        pending_spans: visitor.pending_spans,
        fragments: visitor.fragments,
        fragment_variants: visitor.fragment_variants,
        fragment_sites: visitor.fragment_sites,
        call_fragments: visitor.call_fragment_state.call_fragments,
        runtime_loop_appends: visitor.call_fragment_state.runtime_loop_appends,
        sql_outputs: visitor.outputs.map(|state| Box::new(state.facts)),
        composed_builders: visitor.composed_builders,
        param_append_fragments: visitor.call_fragment_state.param_appends,
        pending_calls: visitor.pending_calls,
        diagnostic_member_queries: visitor.diagnostic_member_queries,
        confirmed_order: visitor.confirmed_order,
        forwarded_sql_slots: visitor.forwarded.sql_index_slots(),
        unproven_member_queries: visitor.unproven_member_queries,
        unread_executor_lines: visitor.member_query_proof.unread_executor_lines,
    }
}
