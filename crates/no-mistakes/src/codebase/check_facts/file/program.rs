use super::super::{playwright_facts::Visits, CheckFileFacts};
use super::{plan::ts_extract_plan, should_store_source, CheckFactVariant};
use crate::codebase::playwright_hooks;
use crate::codebase::ts_source::facts::react_analysis::{self, component::FileAnalysis};
use std::{path::Path, sync::Arc};
pub(crate) fn collect_file_facts_from_program_with_discovery(
    variant: &CheckFactVariant<'_>,
    path: &Path,
    source: &str,
    program: &oxc_ast::ast::Program<'_>,
    owned_source: Option<Arc<str>>,
) -> CheckFileFacts {
    let sql = crate::codebase::postgres_analysis::FileInput {
        root: variant.root,
        path,
        source,
        program,
        plan: variant.plan,
    };
    (crate::codebase::postgres_analysis::hooks().collect_program)(variant, sql, owned_source)
}

pub(crate) fn collect_with_postgres(
    variant: &CheckFactVariant<'_>,
    input: crate::codebase::postgres_analysis::FileInput<'_, '_>,
    owned_source: Option<Arc<str>>,
    sql_bindings: bool,
    finish_sql: impl FnOnce(
        &crate::codebase::ts_source::facts::TsFileFacts,
    ) -> crate::codebase::postgres_analysis::FilePayload,
) -> CheckFileFacts {
    let crate::codebase::postgres_analysis::FileInput {
        root,
        path,
        source,
        program,
        plan,
    } = input;
    let playwright = variant.playwright;
    let flow_test =
        plan.playwright_test_flow && playwright.is_some_and(|p| p.flow_tests().contains(path));
    let mut ts_plan = ts_extract_plan(root, plan, path, playwright);
    ts_plan.module_bindings |= sql_bindings;
    let stored_source = owned_source.or_else(|| {
        (should_store_source(plan, path)
            || (crate::codebase::postgres_analysis::hooks().retain_source)(root, path, plan))
        .then(|| Arc::<str>::from(source))
    });
    let demand = super::prepared_program::Demand {
        request: plan,
        flow_test,
        ts: ts_plan,
    };
    let prepared = super::prepared_program::collect(
        root,
        path,
        demand,
        playwright,
        source,
        program,
        stored_source.clone(),
    );
    let ts = prepared.ts;
    let react = ((plan.react
        && crate::codebase::check_facts::family_scope::applies(&plan.react_paths, path))
        || plan.graph.react)
        .then(|| {
            Arc::new(FileAnalysis {
                forwards: FileAnalysis::forwards(program),
                components: Arc::clone(&ts.react_components),
            })
        });
    let react_usages = plan
        .react_usages
        .then(|| (react_analysis::hooks().extract_usages)(path, source, program));
    let integration = (plan.integration
        && crate::codebase::check_facts::family_scope::applies(&plan.integration_paths, path))
    .then(|| {
        (crate::codebase::testing_analysis::hooks().analyze_integration_program)(
            path,
            program,
            source,
            variant.collect_tests,
        )
    });
    let integration_runner_config = plan.integration_runner_configs.as_ref().and_then(|runner| {
        (crate::codebase::testing_analysis::hooks().runner_parse_program)(
            runner, path, program, source,
        )
    });
    let fused = super::program_walk::collect_fused_check_program(
        path,
        source,
        program,
        plan,
        prepared.semantic.as_ref().map(|built| &built.semantic),
    );
    let server_route_client_boundary = plan.server_route_client_boundary.then(|| {
        if crate::codebase::check_facts::family_scope::applies(&plan.boundary_paths, path) {
            (react_analysis::hooks().extract_server_route_client_boundary)(path, source, program)
        } else {
            Default::default()
        }
    });
    let playwright_fetch = prepared.playwright_fetch;
    let evidence = (prepared.semantic.as_ref(), prepared.visit_targets);
    let visits = Visits::collect(playwright, path, program, source, evidence);
    let (mut playwright_source, playwright) = playwright
        .map(|plan| {
            let hooks = playwright_hooks::hooks();
            let request = playwright_hooks::SourceRequest {
                collect_exports: playwright_fetch.is_some(),
                semantic: prepared.semantic.as_ref().map(|built| &built.semantic),
            };
            let imports = &ts.imported_bindings;
            let source_facts =
                (hooks.source_facts)(root, path, source, program, plan, imports, request);
            let test_facts = (hooks.test_facts)(path, program, source, plan, &prepared.semantic);
            (source_facts, test_facts)
        })
        .unwrap_or_default();
    let playwright_test_flow = prepared
        .semantic
        .as_ref()
        .filter(|_| plan.playwright_test_flow)
        .map(|semantic| {
            crate::playwright::test_flow::collect(
                program,
                source,
                &semantic.semantic,
                &ts.imported_bindings,
                flow_test,
                variant
                    .playwright
                    .and_then(|plan| plan.flow_packages.get(path)),
            )
        })
        .filter(|facts| !facts.is_empty());
    let postgres_file = finish_sql(&ts);
    let symbols = ts.symbols.clone();
    CheckFileFacts {
        nested_controls: plan.nested_control_paths.contains(path).then(|| {
            let semantic = prepared.semantic.as_ref().map(|built| &built.semantic);
            (react_analysis::hooks().extract_nested_controls)(source, program, semantic)
        }),
        fact_extraction_panicked: false,
        test_reliability: prepared.test_reliability,
        duplicate_body_directives: super::duplicate_body_directives(
            plan, path, source, program, false,
        ),
        test_bodies: prepared.semantic.as_ref().and_then(|s| {
            let need = plan.test_body_paths.contains(path);
            let collect = |tokens: &_| {
                crate::codebase::rules::test_no_duplicate_bodies::collect(
                    &s.semantic,
                    source,
                    tokens,
                )
            };
            need.then(|| crate::ast::with_cached_tokens(path, program, collect))
                .flatten()
        }),
        fixture_initializers: prepared.fixture_initializers,
        exported_project_lists: prepared.exported_project_lists,
        lint_suppressions: plan.collect_lint_suppressions(path, program, source),
        vitest_default_excludes: prepared.vitest_default_excludes,
        csp_allowed_origins: crate::codebase::rule_analysis_hooks::collect_csp_allowed_origins(
            path, source, program, plan,
        ),
        dynamodb_access_safety: prepared.dynamodb_access_safety,
        complexity: crate::codebase::rules::complexity::collect_for_plan(
            root, path, source, program, plan,
        ),
        ts: ts.into(),
        production_imports: None,
        source: stored_source,
        symbols,
        legacy_symbols: None,
        react,
        react_usages,
        integration,
        integration_runner_config,
        dynamic_imports: fused.dynamic_imports,
        nextjs_caching: fused.nextjs_caching,
        nextjs_caching_low: fused.nextjs_caching_low,
        storybook: fused.storybook,
        postgres_file,
        sql_source_prerequisites: Default::default(),
        server_route_client_boundary,
        server_route_client_boundary_error: None,
        playwright,
        playwright_test_flow,
        visits,
        playwright_fetch,
        playwright_app_selectors: playwright_source.selectors,
        playwright_app_text_targets: playwright_source.text_targets,
        playwright_static_exports: playwright_source.static_exports.take(),
        integration_route_occurrences: playwright_source.integration_routes,
        parse_error: None,
        legacy_symbol_parse_error: None,
        parsed: true,
    }
}
