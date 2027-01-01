use super::super::{
    domain, literal_sets, react_analysis, router, sql_relations, static_calls, string_literals,
    TsFactContext, TsFactPlan, TsFileFacts,
};
use crate::codebase::lang_frontends::kafka_ts;
use crate::codebase::ts_symbols::{extract_planned_symbols, is_pure_reexport_program};
use crate::codebase::{ts_resources, ts_source::builtin_receivers};
use crate::playwright::analysis::mount;
use std::{path::Path, sync::Arc};
mod ancestry;
mod angular;
mod domain_fields;
mod imports;
mod jsdoc;
mod manual_mocks;
mod mapper;
mod module_initialization;
mod modules;
pub(crate) use jsdoc::JsdocFacts;
#[doc(hidden)]
pub fn collect_file_facts_from_program_with_semantic(
    path: &Path,
    plan: TsFactPlan,
    context: &TsFactContext,
    source: &str,
    program: &oxc_ast::ast::Program<'_>,
    source_state: (Option<String>, Option<Arc<str>>),
    semantic: Option<&oxc_semantic::SemanticBuilderReturn<'_>>,
) -> TsFileFacts {
    let (parse_error, stored_source) = source_state;
    let parsed = parse_error.is_none();
    let playwright_navigation = parsed
        .then(|| domain::collect_playwright_navigation(plan, program, source))
        .flatten();
    let needs_semantic = semantic.is_none();
    let (record_waits, build_queue_semantic) =
        super::queue_semantic_demand(path, context, source, plan.queue_project, needs_semantic);
    // A contextual Pick needs lexical bindings for both the parameter and its type.
    let typed_calls = plan.call_sites
        && program.source_type.is_typescript()
        && source.contains("typeof")
        && source.contains("import");
    let (additional_semantic, mapper_bindings_needed) = mapper::prepare(
        program,
        plan.query_chunk_proofs,
        needs_semantic,
        build_queue_semantic
            || (needs_semantic && (plan.trpc_calls || plan.trpc_router || typed_calls)),
        parsed && context.json_key_uses.is_some(),
    );
    let semantic = semantic.or(additional_semantic.as_ref());
    if parsed {
        context.record_plan_observations(path, source, program, semantic);
    }
    let compare_imports =
        program.source_type.is_typescript() && context.vitest_diff_files.contains(path);
    let full = plan.source_facts || plan.module_bindings || plan.call_arguments || compare_imports;
    let (module_bindings, module_reads) = modules::collect(program, semantic, plan, full, parsed);
    let import_facts = imports::collect(
        program,
        source,
        plan,
        (context, path),
        semantic,
        module_bindings.as_deref(),
        mapper_bindings_needed,
    );
    let (resources, may_mock) = if plan.resources {
        ts_resources::extract_with_mock_candidate(program, source)
    } else {
        Default::default()
    };
    let mocks = manual_mocks::specifiers(program, may_mock, semantic, module_bindings.as_deref());
    let domain = if plan.has_domain_facts() || plan.call_sites {
        let queue_waits = (record_waits, semantic.map(|built| &built.semantic));
        domain::collect_domain_facts(program, path, source, plan, context, queue_waits)
    } else {
        domain::DomainFacts::default()
    };
    let react_components = if plan.react {
        let scoping = semantic.map(|s| s.semantic.scoping());
        (react_analysis::hooks().extract_components)(path, source, program, context, scoping)
    } else {
        Default::default()
    };
    let builtin_calls = builtin_receivers::collect_for_plan(plan, program);
    let sql_relations =
        sql_relations::for_plan(plan, context, path, program, source, parse_error.as_deref());
    let erased_imports =
        no_mistakes_ts_facts::erased_imports::for_plan(program, plan.erased_imports);
    let router = (parsed && plan.symbols)
        .then(|| router::collect(path, program))
        .flatten();
    let effect_calls = if plan.effect_calls {
        domain::collect_effect_calls(&import_facts.function_calls, &context.effect_functions)
    } else {
        Vec::new()
    };
    let string_literals = plan
        .string_literals
        .then(|| Arc::new(string_literals::collect(program)));
    let handler = plan.next_mappings && path.file_stem().is_some_and(|stem| stem == "route");
    let symbols = (plan.symbols || handler)
        .then(|| Arc::new(extract_planned_symbols(program, source, plan.member_reads)));
    let cross_module =
        super::super::cross_module::collect(plan, source, program, semantic, symbols.as_deref());
    let mut facts = TsFileFacts {
        route_lists: if plan.server_routes && parsed {
            no_mistakes_ts_analysis::server_routes_extract::lists::exports(program)
        } else {
            Default::default()
        },
        router,
        kafka_ts: kafka_ts::for_plan(plan, context, path, source, program, semantic),
        sql_relations,
        next_mappings: domain::next_mappings(path, program, plan.next_mappings, !parsed),
        literal_sets: literal_sets::for_file(context, path, program),
        string_literals,
        erased_imports,
        static_calls: static_calls::for_plan(plan, context, path, program, semantic),
        builtin_receiver_calls: builtin_calls.calls,
        builtin_callback_calls: builtin_calls.callbacks,
        known_nonbuiltin_receiver_calls: builtin_calls.known_nonbuiltin,
        ancestry: ancestry::collect(plan, program, source, &import_facts),
        manual_mock_specifiers: mocks,
        manual_forwards: manual_mocks::forwards(program, &import_facts, plan.resources),
        module_bindings,
        module_reads: modules::with_loader_reads(module_reads, &import_facts, plan),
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
        recursion_facts: import_facts.recursion_facts,
        table_calls: import_facts.table_calls,
        effect_calls,
        function_calls: import_facts.function_calls.into(),
        unreachable_call_ranges: import_facts.unreachable_call_ranges,
        import_inactive_call_ranges: import_facts.import_inactive_call_ranges,
        unknown_calls: import_facts.unknown_calls,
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
        is_pure_reexport_module: plan.symbols && is_pure_reexport_program(program),
        inert_module_body: plan.module_initialization
            && parsed
            && module_initialization::is_inert(program),
        has_goto_member: import_facts.has_goto_member,
        jsdoc: jsdoc::collect(program, plan),
        cross_module,
        react_components,
        playwright_navigation,
        next_mount: mount::prepared(path, plan.next_mappings && parsed, program, source),
        next_metadata_exports: if plan.next_mappings && parsed {
            no_mistakes_playwright::next_metadata_exports::generated_exports(
                program,
                source,
                symbols.as_deref(),
            )
        } else {
            Default::default()
        },
        symbols,
        ..Default::default()
    };
    domain_fields::apply(&mut facts, domain);
    angular::apply_resources(&mut facts, program);
    facts.apply_call_demand(plan, context.injected_require);
    facts
}
