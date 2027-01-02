use super::super::executors::MemberQueryProof;
use super::super::{const_literals::LiteralObjects, imported, namespace_imports};
use super::{CollectedCalls, ForwardedState, ScopeVisitor};
use crate::embedded::{
    bindings::sql_statement_type_bindings, relative::PendingRelativeSpan,
    scoped_bindings::ScopedExecutors, EmbeddedSqlOptions, SqlProjectionDemand,
};
use oxc_ast::ast::Program;
use oxc_ast_visit::Visit;
use std::collections::{BTreeMap, HashSet};

mod finish;

pub(crate) fn collect_calls<'a>(
    program: &Program<'a>,
    source: &'a str,
    bindings: &'a HashSet<String>,
    scoped: &'a ScopedExecutors,
    provisional: &'a [PendingRelativeSpan],
    options: &EmbeddedSqlOptions,
    demand: SqlProjectionDemand<'a>,
) -> CollectedCalls {
    let head_calls_only = demand.head_calls_only;
    let imported_namespace_names = namespace_imports::configured_namespaces(program, options);
    let imported_value_origins = namespace_imports::configured_values(program, options, bindings);
    let mut outputs = options.sql_output_helpers.as_ref().map(|_| Box::default());
    let (imported_names, constant_namespaces) =
        imported::value_import_names(program, outputs.as_deref_mut(), options);
    let named = !options.import_specifier.is_empty() && !imported_names.is_empty();
    let shared = demand.shared;
    let vitest_it_imports = shared.map_or_else(
        || super::collected::vitest_imports(program, head_calls_only),
        |s| s.vitest_it_imports(program, head_calls_only),
    );
    let forwarded = shared.map_or_else(
        || crate::forwarding::collect(program),
        |s| s.forwarded(program),
    );
    let sql_statement_types = shared.map_or_else(
        || sql_statement_type_bindings(program),
        |s| s.sql_statement_types(program),
    );
    let set_intrinsic_safe = shared.map_or_else(
        || super::shared::compute_set_intrinsic_safe(program, source, head_calls_only),
        |s| s.set_intrinsic_safe(program, source, head_calls_only),
    );
    let arrays = shared.map_or_else(
        || super::super::local_arrays::LocalArrays::collect(program, source, head_calls_only),
        |s| s.local_arrays(program, source, head_calls_only),
    );
    let collect = || super::collected::collect_functions(program, source, options, head_calls_only);
    let functions = match demand.functions {
        Some(cell) => cell.get_or_init(collect).clone(),
        None => collect(),
    };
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
        reuse_signals: demand.reuse_signals,
        file_queries: demand.file_queries,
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
        choice_truthy_guards: Vec::new(),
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
        forwarded: ForwardedState::from(forwarded),
        executor_alias_refs: Default::default(),
        executor_reference_spans: Default::default(),
        executor_direct_refs: Default::default(),
        executor_invoked_refs: Default::default(),
        calls: Vec::new(),
        object_queries: BTreeMap::new(),
        query_starts: Default::default(),
        confirmed_executors: Default::default(),
        query_results: Default::default(),
        call_spans: Vec::new(),
        imported_names,
        constant_namespaces,
        iife: None,
        fixed_loop: None,
        imported_sites: Default::default(),
        pending_spans: BTreeMap::new(),
        diagnostic_member_queries: BTreeMap::new(),
        pending_calls: Vec::new(),
        confirmed_order: Vec::new(),
        next_seq: 0,
        track_order: named || !provisional.is_empty() || !options.executor_type_names.is_empty(),
        fragments: Vec::new(),
        fragment_variants: Vec::new(),
        fragment_sites: Vec::new(),
        suppress_nested_builder_fragments: 0,
        variant_paths: vec![Vec::new()],
        append_decision_offs: Default::default(),
        variant_guard_owner: None,
        optional_write: None,
        control_depth: 0,
        caught_effect_depth: 0,
        caught_try: None,
        try_leaving_given: Vec::new(),
        break_targets: Vec::new(),
        loop_depth: 0,
        execution_loop: None,
        innermost_loop: None,
        break_ends_loop: false,
        function_scopes: Vec::new(),
        var_scopes: Vec::new(),
        functions,
        sql_statement_types,
        unproven_member_queries: Vec::new(),
        transaction_options: Default::default(),
        literal_objects: LiteralObjects::for_demand(&demand),
        vitest_it_imports,
        finite_cases: Vec::new(),
        guarded_cases: Vec::new(),
        set_intrinsic_safe,
        declaring_const: false,
        declaring_var: false,
        declaring_plain_const: false,
        clause_unions: crate::fx::fx_set(),
        exported_constants: Default::default(),
        function_return_fragments: Default::default(),
        exported_const_records: Default::default(),
        imported_record_escapes: Default::default(),
        unread_appends: Default::default(),
        fragment_uses: Default::default(),
        plain: Default::default(),
        call_fragment_state: Default::default(),
        frozen_aliases: Vec::new(),
        outputs,
        composed_builders: Vec::new(),
        builder_depths: Default::default(),
        blocks: Default::default(),
        arrays,
        site_groups: Default::default(),
    };
    let opened_walk = visitor.prepare_opened_walk(program);
    visitor.visit_program(program);
    visitor.finish_opened_transaction_gaps(opened_walk);
    finish::finish(visitor)
}
#[cfg(all(test, feature = "test-instrumentation"))]
mod summary_pass_tests;
