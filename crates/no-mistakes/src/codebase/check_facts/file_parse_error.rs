use super::CheckFactPlan;
use crate::codebase::dependencies::extract::extract_import_facts_from_program_with_source;
use crate::codebase::ts_source::facts::TsFileFacts;

pub(crate) fn read_facts(
    root: &std::path::Path,
    path: &std::path::Path,
    plan: &CheckFactPlan,
    error: impl std::fmt::Display,
) -> super::CheckFileFacts {
    let detail = error.to_string();
    // Both the batch and standalone projections carry the skipped path in the
    // diagnostic's file field. Keep the reason identical across projections.
    let message = if crate::codebase::ts_source::SourceStore::is_skip_reason(&detail) {
        detail
    } else {
        format!("failed to read {}: {detail}", path.display())
    };
    failure_facts(root, path, plan, message)
}

pub(crate) fn failure_facts(
    root: &std::path::Path,
    path: &std::path::Path,
    plan: &CheckFactPlan,
    parse_error: String,
) -> super::CheckFileFacts {
    super::CheckFileFacts {
        sql_source_prerequisites: super::SqlSourcePrerequisites::failed_source(root, path, plan),
        postgres_file: (crate::codebase::postgres_analysis::hooks().failed_source)(
            root, path, plan,
        ),
        ts: std::sync::Arc::new(TsFileFacts {
            operational_error: Some(parse_error.clone()),
            parse_error: Some(parse_error.clone()),
            ..TsFileFacts::default()
        }),
        parse_error: Some(parse_error),
        server_route_client_boundary: plan.server_route_client_boundary.then(Default::default),
        ..super::CheckFileFacts::default()
    }
}

pub(crate) fn ts_facts(
    plan: &CheckFactPlan,
    (path, source): (&std::path::Path, Option<std::sync::Arc<str>>),
    parsed_source: &str,
    program: &oxc_ast::ast::Program<'_>,
    parse_error: String,
) -> TsFileFacts {
    // A recovered parse keeps the literals it found, as the standalone query does.
    let string_literals = plan.graph.string_literals.then(|| {
        std::sync::Arc::new(crate::codebase::ts_source::facts::collect_string_literals(
            program,
        ))
    });
    let static_calls = crate::codebase::ts_source::facts::static_calls::for_plan(
        plan.graph,
        &plan.graph_context,
        path,
        program,
        None,
    );
    let erased_imports =
        no_mistakes_ts_facts::erased_imports::for_plan(program, plan.graph.erased_imports);
    if !(plan.imports
        || plan.graph.imports
        || plan.graph.function_calls
        || !plan.production_import_paths.is_empty())
    {
        return TsFileFacts {
            parse_error: Some(parse_error),
            source,
            string_literals,
            static_calls,
            erased_imports,
            ..TsFileFacts::default()
        };
    }
    let import_facts = extract_import_facts_from_program_with_source(program, parsed_source);
    let mut facts = TsFileFacts {
        parse_error: Some(parse_error),
        source,
        string_literals,
        static_calls,
        erased_imports,
        imports: import_facts.imports,
        instance_field_imports: import_facts.instance_field_imports,
        callback_arguments: import_facts.callback_arguments,
        uncalled_closures: import_facts.uncalled_closures,
        eager_require_specifiers: import_facts.eager_require_specifiers,
        imported_bindings: import_facts.imported_bindings,
        exported_bindings: import_facts.exported_bindings,
        callable_aliases: import_facts.callable_aliases,
        star_reexport_specifiers: import_facts.star_reexport_specifiers,
        unknown_calls: import_facts.unknown_calls,
        exported_resource_roots: import_facts.exported_resource_roots,
        exported_resource_scopes: import_facts.exported_resource_scopes,
        known_function_scopes: import_facts.known_function_scopes,
        callable_scope_ids: import_facts.callable_scope_ids,
        callable_bindings: import_facts.callable_bindings,
        lexical_scope_parents: import_facts.lexical_scope_parents,
        callable_scopes: import_facts.callable_scopes,
        class_scopes: import_facts.class_scopes,
        class_declaration_lines: import_facts.class_declaration_lines,
        namespaces: import_facts.namespaces,
        exported_functions: import_facts.exported_functions,
        has_unknown_top_level_call: import_facts.has_unknown_top_level_call,
        function_calls: import_facts.function_calls.into(),
        symbol_references: import_facts.symbol_references.into(),
        ..TsFileFacts::default()
    };
    if plan.graph.recursion_facts {
        facts.recursion_facts.failed_imports = no_mistakes_ts_facts::ast::failed_imports();
    }
    facts.apply_call_demand(
        plan.collected_ts_plan(),
        plan.graph_context.injected_require,
    );
    facts
}

pub(crate) fn panic_facts(
    root: &std::path::Path,
    path: &std::path::Path,
    plan: &CheckFactPlan,
    error: String,
    source: Option<std::sync::Arc<str>>,
) -> super::CheckFileFacts {
    let mut facts = failure_facts(root, path, plan, error);
    facts.fact_extraction_panicked = true;
    let store_source = super::file::should_store_source(plan, path);
    if plan.graph.source || store_source {
        std::sync::Arc::make_mut(&mut facts.ts).source = source.clone();
    }
    facts.source = source.filter(|_| store_source);
    facts
}
