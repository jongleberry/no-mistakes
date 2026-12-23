use super::super::executors::MemberQueryProof;
use super::super::{const_literals::LiteralObjects, imported, namespace_imports};
use super::{collected::with_wrappers, CollectedCalls, ForwardedState, ScopeVisitor};
use crate::embedded::{
    bindings::sql_statement_type_bindings, relative::PendingRelativeSpan,
    scoped_bindings::ScopedExecutors, EmbeddedSqlOptions, SqlProjectionDemand,
};
use oxc_ast::ast::Program;
use oxc_ast_visit::Visit;
use std::collections::{BTreeMap, HashSet};
pub(crate) fn collect_calls<'a>(
    program: &Program<'a>,
    source: &'a str,
    bindings: &'a HashSet<String>,
    scoped: &'a ScopedExecutors,
    provisional: &'a [PendingRelativeSpan],
    options: &EmbeddedSqlOptions,
    demand: SqlProjectionDemand,
) -> CollectedCalls {
    let head_calls_only = demand.head_calls_only;
    let imported_namespace_names = namespace_imports::configured_namespaces(program, options);
    let imported_value_origins = namespace_imports::configured_values(program, options, bindings);
    let (imported_names, constant_namespaces) = imported::value_import_names(program);
    let vitest_it_imports = super::collected::vitest_imports(program, head_calls_only);
    let functions = super::collected::collect_functions(program, source, options, head_calls_only);
    let (inventory_helpers, lock_helpers) = super::collected::collect_helpers(
        program,
        source,
        bindings,
        &constant_namespaces,
        imported_value_origins
            .keys()
            .chain(imported_namespace_names.keys())
            .filter(|_| !options.import_specifier.is_empty() && options.track_transaction_helpers)
            .cloned()
            .collect(),
        options,
        &functions,
    );
    let mut visitor = ScopeVisitor {
        #[cfg(feature = "test-instrumentation")]
        lock_summary_passes: 0,
        lock_helper_applications: Default::default(),
        awaited_lock_helper_calls: Default::default(),
        adjacent_discarded_queries: Default::default(),
        helper_argument_capture: None,
        imported_lock_helpers: Vec::new(),
        inventory_helpers,
        inventory_helper_invocations: Vec::new(),
        inventory_fn_starts: Default::default(),
        lock_helpers,
        incomplete_transaction_owners: Default::default(),
        exited_functions: Default::default(),
        stable_primitives: Default::default(),
        stable_tests: Default::default(),
        with_depth: 0,
        const_bind_origins: Default::default(),
        stable_parameter_fields: Default::default(),
        scalar_literals: Default::default(),
        head_calls_only,
        exact_sql_origins: demand.exact_sql_origins || options.exact_constant_origins,
        ratchet_member_sql: demand.ratchet_member_sql,
        source,
        configured_module: options.import_specifier.clone(),
        method_parameters: HashSet::new(),
        executor_options: options,
        query_members: !options.import_specifier.is_empty()
            || options.executor_names.iter().any(|name| name == "query"),
        query_binding: options.uses_legacy_executor_defaults()
            || options.executor_names.iter().any(|name| name == "query"),
        bindings,
        scoped,
        provisional,
        scopes: Vec::new(),
        undeclared_scopes: Vec::new(),
        undeclared_executor_types: Vec::new(),
        executor_methods: super::super::undeclared::methods(options),
        relative_proofs: Vec::new(),
        namespace_proofs: Vec::new(),
        imported_namespace_names,
        imported_value_origins,
        member_query_proof: MemberQueryProof::default(),
        builder_aliases: crate::fx::FxHashMap::default(),
        argument_effects: Vec::new(),
        argument_frames: 0,
        builder_reference_exemptions: Vec::new(),
        consumed_links: Default::default(),
        statement_calls: Default::default(),
        preproof_references: Default::default(),
        escaped_forwarded: Default::default(),
        forwarded_bodies: Default::default(),
        forwarded: ForwardedState::from(crate::forwarding::collect(program)),
        executor_alias_refs: Default::default(),
        executor_reference_spans: Default::default(),
        executor_direct_refs: Default::default(),
        executor_invoked_refs: Default::default(),
        calls: Vec::new(),
        call_spans: Vec::new(),
        imported_names,
        constant_namespaces,
        iife: None,
        imported_sites: Default::default(),
        pending_spans: BTreeMap::new(),
        diagnostic_member_queries: BTreeMap::new(),
        pending_calls: Vec::new(),
        confirmed_order: Vec::new(),
        next_seq: 0,
        track_order: !provisional.is_empty() || !options.executor_type_names.is_empty(),
        fragments: Vec::new(),
        fragment_variants: Vec::new(),
        fragment_sites: Vec::new(),
        suppress_nested_builder_fragments: 0,
        variant_paths: vec![Vec::new()],
        append_decision_offs: Default::default(),
        variant_guard_owner: None,
        control_depth: 0,
        caught_effect_depth: 0,
        caught_try: None,
        loop_depth: 0,
        execution_loop: None,
        function_scopes: Vec::new(),
        var_scopes: Vec::new(),
        functions,
        sql_statement_types: sql_statement_type_bindings(program),
        unproven_member_queries: Vec::new(),
        transaction_options: Default::default(),
        literal_objects: LiteralObjects::for_demand(&demand),
        vitest_it_imports,
        finite_cases: Vec::new(),
        guarded_cases: Vec::new(),
        set_intrinsic_safe: head_calls_only
            || !(source.contains("Set") || source.contains("\\u"))
            || super::super::guarded_sql::intrinsic_safe(program),
        declaring_const: false,
        declaring_plain_const: false,
        clause_unions: crate::fx::fx_set(),
        exported_constants: Default::default(),
        exported_const_records: Default::default(),
        imported_record_escapes: Default::default(),
        plain: Default::default(),
        call_fragment_state: Default::default(),
        frozen_aliases: Vec::new(),
        composed_builders: Vec::new(),
        site_groups: Default::default(),
    };
    visitor.visit_program(program);
    visitor.flush_plain_returns();
    if options.track_transaction_helpers {
        visitor.finish_transaction_helper_facts();
    }
    visitor.downgrade_escaped_member_calls();
    if !head_calls_only {
        visitor.finish_const_splices();
    }
    visitor.finish_executor_references();
    visitor.discard_forwarded_obligations();
    super::super::observability::record(&visitor.calls);
    if options.track_transaction_helpers {
        visitor.finish_transaction_isolation();
    }
    let pending_imported = super::collected::finalize_pending(&mut visitor);
    let lock_helper_summaries = if options.track_transaction_helpers {
        visitor.lock_helper_summaries()
    } else {
        Default::default()
    };
    CollectedCalls {
        #[cfg(feature = "test-instrumentation")]
        lock_summary_passes: visitor.lock_summary_passes,
        lock_helper_summaries,
        imported_lock_helpers: visitor.imported_lock_helpers,
        inventory_helpers: visitor.inventory_helpers,
        inventory_helper_invocations: visitor.inventory_helper_invocations,
        typed: with_wrappers(visitor.member_query_proof.typed, &visitor.functions, scoped),
        transaction_callbacks: visitor.member_query_proof.transaction_callbacks,
        undeclared_executor_types: visitor.undeclared_executor_types,
        calls: visitor.calls,
        call_spans: visitor.call_spans,
        exported_helpers: visitor.functions.exported_helpers(),
        exported_programs: visitor.functions.take_programs(),
        exported_constants: visitor.exported_constants,
        exported_const_records: visitor.exported_const_records,
        imported_record_escapes: visitor.imported_record_escapes.into_iter().collect(),
        pending_imported,
        pending_spans: visitor.pending_spans,
        fragments: visitor.fragments,
        fragment_variants: visitor.fragment_variants,
        fragment_sites: visitor.fragment_sites,
        call_fragments: visitor.call_fragment_state.call_fragments,
        runtime_loop_appends: visitor.call_fragment_state.runtime_loop_appends,
        composed_builders: visitor.composed_builders,
        param_append_fragments: visitor.call_fragment_state.param_appends,
        pending_calls: visitor.pending_calls,
        diagnostic_member_queries: visitor.diagnostic_member_queries,
        confirmed_order: visitor.confirmed_order,
        forwarded_sql_slots: visitor.forwarded.sql_index_slots(),
        unproven_member_queries: visitor.unproven_member_queries,
    }
}
#[cfg(all(test, feature = "test-instrumentation"))]
mod summary_pass_tests;
