use super::super::{domain, TsFactContext, TsFactPlan, TsFileFacts};
use crate::codebase::dependencies::extract::extract_import_facts_with_forwarders;
use crate::codebase::ts_source::{builtin_receivers, module_facts};
use crate::codebase::ts_symbols::{extract_planned_symbols, is_pure_reexport_program};
use std::{path::Path, sync::Arc};
mod ancestry;
mod mapper;
mod module_initialization;
mod modules;
pub(crate) fn collect_file_facts_from_program_with_semantic(
    path: &Path,
    plan: TsFactPlan,
    context: &TsFactContext,
    source: &str,
    program: &oxc_ast::ast::Program<'_>,
    source_state: (Option<String>, Option<Arc<str>>),
    semantic: Option<&oxc_semantic::SemanticBuilderReturn<'_>>,
) -> TsFileFacts {
    let (parse_error, stored_source) = source_state;
    let inert_module_body = plan.module_initialization
        && parse_error.is_none()
        && module_initialization::is_inert(program);
    let playwright_navigation = parse_error
        .is_none()
        .then(|| domain::collect_playwright_navigation(plan, program, source))
        .flatten();
    let needs_semantic = semantic.is_none();
    let (record_waits, build_queue_semantic) =
        super::queue_semantic_demand(path, context, source, plan.queue_project, needs_semantic);
    let (additional_semantic, mapper_bindings_needed) = mapper::prepare(
        program,
        plan.query_chunk_proofs,
        needs_semantic,
        build_queue_semantic || (needs_semantic && (plan.trpc_calls || plan.trpc_router)),
        parse_error.is_none() && context.json_key_uses.is_some(),
    );
    let semantic = semantic.or(additional_semantic.as_ref());
    let cross_module = super::super::cross_module::collect(plan, source, program, semantic);
    if parse_error.is_none() {
        context.record_plan_observations(path, source, program, semantic);
    }
    let compare_imports =
        program.source_type.is_typescript() && context.vitest_diff_files.contains(path);
    let full = plan.module_bindings || plan.call_arguments || compare_imports;
    let (module_bindings, module_reads) =
        modules::collect(program, semantic, plan, full, parse_error.is_none());
    let import_facts = if plan.needs_import_facts() {
        let forwarders = module_bindings
            .as_ref()
            .map(|facts| Arc::clone(&facts.transparent_receiver_writes))
            .unwrap_or_else(|| match semantic {
                Some(built) => Arc::new(module_facts::arguments::transparent_receiver_writes(
                    &built.semantic,
                )),
                None => module_facts::arguments::transparent_receiver_writes_from_program(program),
            });
        crate::diagnostics::hot_files::with_file(path, || {
            let mapper_bindings = mapper::binding_spans(semantic, mapper_bindings_needed);
            extract_import_facts_with_forwarders(
                program,
                source,
                plan,
                (context, path),
                forwarders,
                mapper_bindings,
            )
        })
    } else {
        Default::default()
    };
    let resources = if plan.resources {
        crate::codebase::ts_resources::extract(program, source)
    } else {
        Default::default()
    };
    let symbols = plan.symbols.then(|| {
        let symbols = extract_planned_symbols(program, source, plan.member_reads);
        Arc::new(symbols)
    });
    let is_pure_reexport_module = plan.symbols && is_pure_reexport_program(program);
    let domain = if plan.has_domain_facts() || plan.call_sites {
        let queue_waits = (record_waits, semantic.map(|built| &built.semantic));
        domain::collect_domain_facts(program, path, source, plan, context, queue_waits)
    } else {
        domain::DomainFacts::default()
    };
    let effect_calls = if plan.effect_calls {
        domain::collect_effect_calls(&import_facts.function_calls, &context.effect_functions)
    } else {
        Vec::new()
    };
    let react_components = if plan.react {
        (super::super::react_analysis::hooks().extract_components)(path, source, program, context)
    } else {
        Default::default()
    };
    let sql_relations = super::super::sql_relations::for_plan(
        plan,
        context,
        path,
        program,
        source,
        parse_error.as_deref(),
    );
    let builtin_calls = builtin_receivers::collect_for_plan(plan, program);
    let mut facts = TsFileFacts {
        sql_relations,
        literal_sets: super::super::literal_sets::for_file(context, path, program),
        string_literals: plan
            .string_literals
            .then(|| Arc::new(super::super::string_literals::collect(program))),
        erased_imports: if plan.erased_imports {
            no_mistakes_ts_facts::erased_imports::collect(program)
        } else {
            Default::default()
        },
        static_calls: super::super::static_calls::for_plan(plan, context, path, program, semantic),
        builtin_receiver_calls: builtin_calls.calls,
        builtin_callback_calls: builtin_calls.callbacks,
        known_nonbuiltin_receiver_calls: builtin_calls.known_nonbuiltin,
        ancestry: ancestry::collect(plan, program, source, &import_facts),
        module_bindings,
        module_reads,
        operational_error: None,
        parse_error,
        fatal_parse_error: false,
        source: stored_source.or_else(|| plan.source.then(|| Arc::<str>::from(source))),
        imports: import_facts.imports,
        instance_field_imports: import_facts.instance_field_imports,
        callback_arguments: import_facts.callback_arguments,
        uncalled_closures: import_facts.uncalled_closures,
        immediate_calls: import_facts.immediate_calls,
        eager_require_specifiers: import_facts.eager_require_specifiers,
        imported_bindings: import_facts.imported_bindings,
        exported_bindings: import_facts.exported_bindings,
        value_flow: import_facts.value_flow,
        callable_aliases: import_facts.callable_aliases,
        star_reexport_specifiers: import_facts.star_reexport_specifiers,
        per_item_calls: import_facts.per_item_calls,
        table_calls: import_facts.table_calls,
        function_calls: import_facts.function_calls.into(),
        unreachable_call_ranges: import_facts.unreachable_call_ranges,
        import_inactive_call_ranges: import_facts.import_inactive_call_ranges,
        unknown_calls: import_facts.unknown_calls,
        call_sites: domain.call_sites,
        call_owners: domain.call_owners,
        resource_calls: resources.calls,
        resource_diagnostics: resources.diagnostics,
        symbol_references: import_facts.symbol_references.into(),
        erased_references: import_facts.erased_references,
        exported_functions: import_facts.exported_functions,
        exported_resource_roots: import_facts.exported_resource_roots,
        exported_resource_scopes: import_facts.exported_resource_scopes,
        known_function_scopes: import_facts.known_function_scopes,
        callable_scope_ids: import_facts.callable_scope_ids,
        callable_bindings: import_facts.callable_bindings,
        callable_binding_declared_at: import_facts.callable_binding_declared_at,
        class_member_callable_ids: import_facts.class_member_callable_ids,
        static_getter_callable_ids: import_facts.static_getter_callable_ids,
        static_setter_callable_ids: import_facts.static_setter_callable_ids,
        lexical_scope_parents: import_facts.lexical_scope_parents,
        callable_scopes: import_facts.callable_scopes,
        class_scopes: import_facts.class_scopes,
        abstract_classes: import_facts.abstract_classes,
        receiver_dispatch: import_facts.receiver_dispatch,
        private_instance_methods: import_facts.private_instance_methods,
        instance_members: import_facts.instance_members,
        initialized_fields: import_facts.initialized_fields,
        private_constructor_classes: import_facts.private_constructor_classes,
        class_declaration_lines: import_facts.class_declaration_lines,
        namespaces: import_facts.namespaces,
        has_unknown_top_level_call: import_facts.has_unknown_top_level_call,
        is_pure_reexport_module,
        inert_module_body,
        has_goto_member: import_facts.has_goto_member,
        symbols,
        cross_module,
        route_refs: domain.route_refs,
        route_helpers: domain.route_helpers,
        route_helper_imports: domain.route_helper_imports,
        route_helper_refs: domain.route_helper_refs,
        backend_routes: domain.backend_routes,
        queue_usage: domain.queue.usage,
        queue_definitions: domain.queue.definitions,
        queue_project: domain.queue.project,
        http_calls: domain.http_calls,
        project_http_calls: domain.project_http_calls,
        process_spawns: domain.process_spawns,
        process_spawn_gaps: domain.process_spawn_gaps,
        server_routes: domain.server_routes,
        react_components,
        effect_calls,
        rsc_environment: domain.rsc_environment,
        trpc_procedures: domain.trpc_procedures,
        trpc_calls: domain.trpc_calls,
        playwright_navigation,
        call_demand: Default::default(),
    };
    facts.apply_call_demand(plan, context.injected_require);
    facts
}
