use super::super::{CheckFactPlan, PlaywrightFactPlan};
use super::plan::ts_extract_context;
use crate::codebase::testing_analysis::reliability::{
    playwright_provenance::FixtureInitializers, ExportedProjectLists, Location,
};
use crate::codebase::testing_analysis::{self, vitest_excludes::CollectedExcludes};
use crate::codebase::ts_source::facts::{self, TsFactPlan, TsFileFacts};
use no_mistakes_dynamodb_engine::ts::PreparedDynamoFile;
use oxc_ast::ast::{ModuleDeclaration, Program};
use oxc_semantic::{SemanticBuilder, SemanticBuilderReturn};
use std::{path::Path, sync::Arc};

// File-specific annotation candidates extend the request demand before its
// single semantic/fact pass; no competing collector is created.
pub(super) struct Demand<'a> {
    pub request: &'a CheckFactPlan,
    pub flow_test: bool,
    pub ts: TsFactPlan,
}

pub(super) struct PreparedProgramFacts<'a> {
    pub visit_targets: Vec<no_mistakes_playwright::playwright_urls::visits::Candidate<'a>>,
    pub ts: TsFileFacts,
    pub semantic: Option<SemanticBuilderReturn<'a>>,
    pub test_reliability: Vec<Location>,
    pub vitest_default_excludes: CollectedExcludes,
    pub fixture_initializers: Option<FixtureInitializers>,
    pub exported_project_lists: Option<ExportedProjectLists>,
    pub playwright_fetch: Option<crate::fetch::file_facts::ParsedFileFacts>,
    pub dynamodb_access_safety: Vec<(Vec<String>, PreparedDynamoFile)>,
}

pub(super) fn collect<'a>(
    root: &Path,
    path: &Path,
    plan: Demand<'_>,
    playwright: Option<&PlaywrightFactPlan>,
    source: &str,
    program: &'a Program<'a>,
    stored_source: Option<Arc<str>>,
) -> PreparedProgramFacts<'a> {
    let reliability_demand = plan.request.test_reliability_paths.get(path);
    let has_export = program.body.iter().any(|statement| {
        statement
            .as_module_declaration()
            .is_some_and(ModuleDeclaration::is_export)
    });
    let fixture_support = (plan.request.playwright_fixture_support
        || plan.request.playwright_test_flow)
        && has_export;
    let project_list_exports = plan.request.test_reliability_project_lists && has_export;
    let local_project_lists = plan.request.test_reliability_project_lists
        && (testing_analysis::hooks().has_local_project_list_exports)(program);
    let fixture_has_initializers = fixture_support;
    let vitest = &plan.request.vitest_default_exclude_paths;
    let selected_vitest = vitest.contains(path);
    let collect_vitest = selected_vitest
        || (!vitest.is_empty()
            && (testing_analysis::hooks().has_vitest_candidate_exports)(program));
    let dynamodb = plan.request.dynamodb_access_safety_scans.get(path);
    let barrel = playwright.filter(|_| has_export);
    let visit_targets = barrel
        .map(|_| no_mistakes_playwright::playwright_urls::visits::targets(program))
        .unwrap_or_default();
    let semantic = (collect_vitest
        || !visit_targets.is_empty()
        || barrel
            .is_some_and(|_| super::super::playwright_facts::has_factory_declaration(program))
        || (plan.request.dynamic_imports && needs_import_semantics(source))
        || dynamodb.is_some()
        || reliability_demand.is_some()
        || plan.request.test_body_paths.contains(path)
        || (plan.ts.component_spreads && program.source_type.is_jsx())
        || plan.flow_test
        || fixture_has_initializers
        || local_project_lists
        || playwright.and_then(|plan| plan.file(path)).is_some())
    .then(|| {
        no_mistakes_ts_facts::hooks::record_work("ts_facts.prepared_semantic_builds", 1);
        SemanticBuilder::new()
            .with_build_nodes(true)
            .with_check_syntax_error(true)
            .build(program)
    });
    if plan.request.playwright_test_flow && semantic.is_some() {
        if let Some(observer) = crate::diagnostics::current() {
            observer.increment("playwright.flow_semantic_files", 1);
        }
    }
    let mut ts_plan = plan.ts;
    // Barrel files can carry navigation bindings without a local target.
    ts_plan.symbols |= barrel.is_some();
    ts_plan.imports |=
        barrel.is_some() || fixture_support || project_list_exports || plan.flow_test;
    let ts = facts::collect_file_facts_from_program_with_semantic(
        path,
        ts_plan,
        &ts_extract_context(root, plan.request),
        source,
        program,
        (None, stored_source),
        semantic.as_ref(),
    );
    let test_reliability =
        reliability_demand
            .zip(semantic.as_ref())
            .map_or_else(Vec::new, |(demand, semantic)| {
                (testing_analysis::hooks().collect_reliability)(
                    *demand,
                    source,
                    program,
                    &semantic.semantic,
                )
            });
    let fixture_initializers = semantic
        .as_ref()
        .filter(|_| fixture_has_initializers)
        .map(|semantic| {
            (testing_analysis::hooks().collect_fixture_initializers)(
                program,
                &semantic.semantic,
                &ts.exported_bindings,
            )
        })
        .filter(|fixtures| {
            !fixtures.values.is_empty()
                || !fixtures.uncertain.is_empty()
                || !fixtures.wrappers.is_empty()
        });
    let exported_project_lists = semantic
        .as_ref()
        .filter(|_| local_project_lists)
        .map(|semantic| {
            (testing_analysis::hooks().collect_exported_project_lists)(
                source,
                program,
                &semantic.semantic,
            )
        })
        .filter(|lists| !lists.is_empty());
    let vitest_default_excludes = if collect_vitest {
        semantic
            .as_ref()
            .map_or_else(CollectedExcludes::default, |semantic| {
                (testing_analysis::hooks().collect_vitest_excludes)(
                    program,
                    source,
                    &semantic.semantic,
                    selected_vitest,
                )
            })
    } else {
        CollectedExcludes::default()
    };
    let dynamodb_access_safety = dynamodb
        .zip(semantic.as_ref())
        .map(|(wrapper_sets, built)| {
            let bindings = Arc::new(
                no_mistakes_ts_facts::ast::value_binding_spans_from_semantic(&built.semantic),
            );
            let rel = crate::codebase::ts_source::relative_slash_path(root, path);
            wrapper_sets
                .iter()
                .map(|w| {
                    (
                        w.clone(),
                        no_mistakes_dynamodb_engine::ts::extract_ts_program_facts_with_bindings(
                            &rel,
                            program,
                            source,
                            w,
                            Arc::clone(&bindings),
                        ),
                    )
                })
                .collect()
        })
        .unwrap_or_default();
    let playwright_fetch = playwright.filter(|p| p.contains_source(path)).map(|_| {
        crate::fetch::file_facts::ParsedFileFacts::from_program(path, root, source, program)
    });
    PreparedProgramFacts {
        visit_targets,
        ts,
        vitest_default_excludes,
        semantic,
        test_reliability,
        fixture_initializers,
        exported_project_lists,
        playwright_fetch,
        dynamodb_access_safety,
    }
}

fn needs_import_semantics(source: &str) -> bool {
    source.contains("import")
        || ["bun:test", "mock", "Mock", "\\u"]
            .iter()
            .any(|name| source.contains(name))
}
