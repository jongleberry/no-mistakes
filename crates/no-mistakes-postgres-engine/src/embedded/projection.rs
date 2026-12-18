use super::{
    bindings, executor_bindings, placeholders, scoped_bindings, walk, EmbeddedSqlFileFacts,
    EmbeddedSqlOptions, Path, PendingRelativeScope, Program,
};

pub fn extract_embedded_sql_from_program_with_projections(
    path: &Path,
    program: &Program<'_>,
    source: &str,
    options: &EmbeddedSqlOptions,
    demand: (bool, bool),
) -> EmbeddedSqlFileFacts {
    let mut scoped = scoped_bindings::collect(program, options);
    extract_with_scopes(path, program, source, options, demand, &mut scoped)
}

pub fn extract_with_scopes(
    path: &Path,
    program: &Program<'_>,
    source: &str,
    options: &EmbeddedSqlOptions,
    (head_calls_only, exact_sql_origins): (bool, bool),
    scoped: &mut scoped_bindings::ScopedCollection,
) -> EmbeddedSqlFileFacts {
    extract_with_scope_demand(
        path,
        program,
        source,
        options,
        SqlProjectionDemand {
            head_calls_only,
            exact_sql_origins,
            ratchet_member_sql: false,
        },
        scoped,
    )
}

#[doc(hidden)]
#[derive(Clone, Copy, Default)]
pub struct SqlProjectionDemand {
    pub head_calls_only: bool,
    pub exact_sql_origins: bool,
    pub ratchet_member_sql: bool,
}

#[doc(hidden)]
pub fn extract_with_scope_demand(
    path: &Path,
    program: &Program<'_>,
    source: &str,
    options: &EmbeddedSqlOptions,
    demand: SqlProjectionDemand,
    scoped: &mut scoped_bindings::ScopedCollection,
) -> EmbeddedSqlFileFacts {
    record_embedded_collection!();
    let bindings = executor_bindings(program, options);
    let mut executor_bindings: Vec<String> = bindings
        .iter()
        .filter(|binding| binding.as_str() != self::bindings::MEMBER_QUERY_OPT_IN)
        .cloned()
        .collect();
    executor_bindings.sort();
    let mut collected = walk::collect_calls(
        program,
        source,
        &bindings,
        &scoped.executors,
        &scoped.spans,
        options,
        demand,
    );
    #[cfg(feature = "test-instrumentation")]
    let _ = collected.lock_summary_passes;
    scoped.prune_unused_diagnostic_candidates(&collected.undeclared_executor_types);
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
    collected.typed.module = scoped.executors.parameters.module.clone();
    EmbeddedSqlFileFacts {
        lock_helper_summaries: collected.lock_helper_summaries,
        imported_lock_helpers: collected.imported_lock_helpers,
        transaction_callbacks: collected.transaction_callbacks,
        matched_factory_names,
        matched_type_names,
        path: path.to_path_buf(),
        executor_bindings,
        calls: collected.calls,
        undeclared_executor_types: collected.undeclared_executor_types,
        call_spans: collected.call_spans,
        forwarded_sql_slots: collected.forwarded_sql_slots,
        exported_helpers: collected.exported_helpers,
        exported_programs: collected.exported_programs,
        exported_constants: collected.exported_constants,
        pending_imported: collected.pending_imported,
        imported_call_lines: Default::default(),
        source_comment_spans: program
            .comments
            .iter()
            .map(|comment| (comment.span.start, comment.span.end))
            .collect(),
        fragments,
        fragment_variants: collected.fragment_variants,
        fragment_sites: collected.fragment_sites,
        call_fragments: collected.call_fragments,
        runtime_loop_appends: collected.runtime_loop_appends,
        param_append_fragments: collected.param_append_fragments,
        pending_relative: PendingRelativeScope {
            typed: collected.typed,
            candidates: std::mem::take(&mut scoped.candidates),
            spans: std::mem::take(&mut scoped.spans),
            calls: std::mem::take(&mut collected.pending_calls),
            diagnostic_member_queries: collected.diagnostic_member_queries,
            confirmed_order: std::mem::take(&mut collected.confirmed_order),
            call_spans: collected.pending_spans,
        },
        unproven_member_queries: collected.unproven_member_queries,
        postgres_rule_ids: Vec::new(),
        record_unproven_spans: true,
        ratchet_unproven: demand.ratchet_member_sql.then(Vec::new),
    }
}
