use super::super::{playwright_facts::Visits, CheckFileFacts};
use super::{plan::ts_extract_plan, program_walk, should_store_source, CheckFactVariant};
use crate::codebase::ts_source::facts::react_analysis::{self, component::FileAnalysis};
use crate::codebase::{check_facts::family_scope, playwright_hooks, postgres_analysis};
use std::{path::Path, sync::Arc};
#[doc(hidden)]
pub fn collect_file_facts_from_program_with_discovery(
    sources: Option<&crate::codebase::ts_source::SourceStore>,
    variant: &CheckFactVariant<'_>,
    path: &Path,
    source: &str,
    program: &oxc_ast::ast::Program<'_>,
    owned_source: Option<Arc<str>>,
) -> CheckFileFacts {
    let sql = postgres_analysis::FileInput {
        root: variant.root,
        path,
        source,
        program,
        plan: variant.plan,
    };
    (postgres_analysis::hooks().collect_program)(sources, variant, sql, owned_source)
}

#[doc(hidden)]
pub fn collect_with_postgres(
    sources: Option<&crate::codebase::ts_source::SourceStore>,
    variant: &CheckFactVariant<'_>,
    input: postgres_analysis::FileInput<'_, '_>,
    owned_source: Option<Arc<str>>,
    sql_bindings: bool,
    finish_sql: impl FnOnce(
        &crate::codebase::ts_source::facts::TsFileFacts,
    ) -> postgres_analysis::FilePayload,
) -> CheckFileFacts {
    let postgres_analysis::FileInput {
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
            || (postgres_analysis::hooks().retain_source)(root, path, plan))
        .then(|| Arc::<str>::from(source))
    });
    let demand = super::prepared_program::Demand {
        sources,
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
    let react = ((plan.react && family_scope::applies(&plan.react_paths, path))
        || plan.graph.react)
        .then(|| {
            Arc::new(FileAnalysis {
                forwards: FileAnalysis::forwards(program),
                components: Arc::clone(&ts.react_components),
            })
        });
    let semantic = prepared.semantic.as_ref().map(|built| &built.semantic);
    let react_usages = plan
        .react_usages
        .then(|| (react_analysis::hooks().extract_usages)(path, source, program, semantic));
    let integration = (plan.integration && family_scope::applies(&plan.integration_paths, path))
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
    let fused = program_walk::collect_fused_check_program(path, source, program, plan, semantic);
    let server_route_client_boundary = plan.server_route_client_boundary.then(|| {
        let scoped = super::super::family_scope::applies(&plan.boundary_paths, path);
        let scope = semantic.map(|s| s.scoping());
        react_analysis::boundary_facts(path, source, program, scoped, &ts, scope)
    });
    let playwright_fetch = prepared.playwright_fetch;
    let evidence = (prepared.semantic.as_ref(), prepared.visit_targets);
    let visits = Visits::collect(playwright, path, program, source, evidence);
    let (mut playwright_source, playwright) = playwright
        .map(|plan| {
            let hooks = playwright_hooks::hooks();
            let request = playwright_hooks::SourceRequest {
                collect_exports: playwright_fetch.is_some(),
                semantic,
            };
            let imports = &ts.imported_bindings;
            let source_facts =
                (hooks.source_facts)(root, path, source, program, plan, imports, request);
            let test_facts = (hooks.test_facts)(path, program, source, plan, &prepared.semantic);
            (source_facts, test_facts)
        })
        .unwrap_or_default();
    let flow = variant.playwright;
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
                flow.map_or(&[], |plan| plan.flow_navigation_helpers.as_slice()),
                flow.and_then(|plan| plan.flow_packages.get(path)),
            )
        })
        .filter(|facts| !facts.is_empty());
    let postgres_file = finish_sql(&ts);
    let hooks = react_analysis::hooks();
    let nested = plan.nested_control_paths.contains(path);
    let shared = plan.shared_pending_id_paths.contains(path);
    use crate::codebase::rules::no_fresh_idempotency_key_in_retry::collect_program_opaque as retry;
    let retry_idempotency = plan
        .retry_idempotency
        .then(|| retry(source, program, semantic));
    let csp = crate::codebase::rule_analysis_hooks::collect_csp_allowed_origins;
    let cx = crate::codebase::rules::complexity::collect_for_plan;
    let dups = super::duplicate_body_directives;
    CheckFileFacts {
        nested_controls: nested.then(|| (hooks.extract_nested_controls)(source, program, semantic)),
        shared_pending_id: shared
            .then(|| (hooks.extract_shared_pending_id)(source, program, semantic)),
        retry_idempotency,
        fact_extraction_panicked: false,
        test_reliability: prepared.test_reliability,
        duplicate_body_directives: dups(plan, path, source, program, false),
        test_bodies: prepared.semantic.as_ref().and_then(|s| {
            let need = plan.test_body_paths.contains(path);
            let collect = |tokens: &_| {
                (crate::codebase::testing_analysis::hooks().collect_test_bodies)(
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
        csp_allowed_origins: csp(path, source, program, plan),
        dynamodb_access_safety: prepared.dynamodb_access_safety,
        complexity: cx(root, path, source, program, plan),
        symbols: ts.symbols.clone(),
        ts: ts.into(),
        production_imports: None,
        source: stored_source,
        legacy_symbols: None,
        react,
        react_usages,
        integration,
        integration_runner_config,
        dynamic_imports: fused.dynamic_imports.map(Box::new),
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
