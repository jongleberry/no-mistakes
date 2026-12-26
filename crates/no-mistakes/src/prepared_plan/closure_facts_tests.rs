use super::super::{
    closure_edges::{initial_frontier, ClosureFiles, ClosureScope},
    tests::framework_args,
    PreparedTestPlanRequest,
};
use super::collect_ts_closure_facts;
use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::dependencies::graph::{
    ts_fact_plan_and_context_for_plan_with_prepared, GraphFiles, TsFactLookup,
};
use crate::codebase::ts_resolver::ImportResolutionCache;
use crate::tests::TestFramework;
use std::path::{Path, PathBuf};
use std::sync::Arc;

struct ClosureOutcome {
    facts: Box<dyn TsFactLookup>,
    final_files: Vec<PathBuf>,
    closure_count: usize,
}

fn broad_request(entrypoints: Vec<String>) -> (tempfile::TempDir, PreparedTestPlanRequest) {
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/plan-scope-broad-closure");
    let fixture = crate::test_support::materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();
    crate::test_support::git_init(&root);
    crate::test_support::git_commit_all(&root, "init");
    let mut args = framework_args(&root, TestFramework::Vitest);
    args.changed_file = vec![root.join("app/src/main.ts")];
    args.entrypoints = entrypoints;
    let request = PreparedTestPlanRequest::prepare(&args).unwrap();
    (fixture, request)
}

fn collect_for(request: &PreparedTestPlanRequest) -> ClosureOutcome {
    let (fact_plan, fact_context) = ts_fact_plan_and_context_for_plan_with_prepared(
        &request.root,
        request.graph_plan,
        &request.prepared_graph_config,
    );
    let discovery_lookup = GraphFiles::from_files_with_resource_candidates_excluding_indexable(
        request.discovery_files.clone(),
        Vec::new(),
        &request.excluded_configs,
    );
    let session = AnalysisSession::disabled();
    let import_cache = ImportResolutionCache::sharing_exact_scopes();
    let resolver = crate::codebase::ts_resolver::ScopedImportResolver::new_in_session(
        &request.tsconfig_catalog,
        &discovery_lookup,
        session.as_ref(),
    )
    .with_shared_cache(&import_cache);
    let explicit_set: crate::fx::PathSet = request
        .seed_inventory
        .explicit_inputs
        .iter()
        .cloned()
        .collect();
    let mut files = ClosureFiles {
        included: request.seed_inventory.seed_files.iter().cloned().collect(),
        paths: request.seed_inventory.seed_files.clone(),
        added_count: 0,
    };
    let frontier = initial_frontier(&files.paths, &explicit_set, &request.excluded_configs);
    let facts = collect_ts_closure_facts(
        request,
        fact_plan,
        &fact_context,
        &ClosureScope {
            session: &session,
            jest: Vec::new(),
            resolver: &resolver,
            workspace: request.prepared_graph_config.workspace(),
            lookup: &discovery_lookup,
            explicit_set: &explicit_set,
            excluded_configs: &request.excluded_configs,
        },
        &mut files,
        frontier,
    );
    ClosureOutcome {
        facts,
        final_files: files.paths,
        closure_count: files.added_count,
    }
}

fn relative(root: &Path, outcome: &ClosureOutcome) -> Vec<String> {
    outcome
        .final_files
        .iter()
        .map(|path| crate::codebase::ts_source::relative_slash_path(root, path))
        .collect()
}

#[test]
fn broad_scope_parses_discovery_once_without_widening_closure() {
    let (_fixture, request) = broad_request(Vec::new());
    let observer = crate::diagnostics::InvocationObserver::new(true);
    let outcome =
        crate::diagnostics::with_observer(Some(Arc::clone(&observer)), || collect_for(&request));

    assert_eq!(
        observer
            .snapshot()
            .work
            .get("ts_facts.collections")
            .copied()
            .unwrap_or(0),
        1
    );
    let noise = request.root.join("unrelated/noise.ts");
    assert!(
        outcome.facts.get_ts_facts(&noise).is_some(),
        "broad collection should parse the discovery set before the first wave"
    );
    assert!(
        !outcome.final_files.contains(&noise),
        "facts parsed for sharing must not widen the closure: {:#?}",
        relative(&request.root, &outcome)
    );
    assert!(outcome
        .final_files
        .contains(&request.root.join("shared/dep.ts")));
    assert_eq!(outcome.closure_count, 1);
}

#[test]
fn broad_scope_parses_explicit_ignored_seed_with_discovery() {
    let (_fixture, request) = broad_request(vec!["app/src/generated.ts".to_string()]);
    let observer = crate::diagnostics::InvocationObserver::new(true);
    let outcome =
        crate::diagnostics::with_observer(Some(Arc::clone(&observer)), || collect_for(&request));

    assert_eq!(
        observer
            .snapshot()
            .work
            .get("ts_facts.collections")
            .copied()
            .unwrap_or(0),
        1
    );
    let generated = request.root.join("app/src/generated.ts");
    assert!(outcome.facts.get_ts_facts(&generated).is_some());
    assert!(
        outcome.final_files.contains(&generated),
        "explicit seeds outside discovery must remain in the closure: {:#?}",
        relative(&request.root, &outcome)
    );
    assert!(outcome
        .final_files
        .contains(&request.root.join("shared/dep.ts")));
}

#[test]
fn cargo_keeps_included_typescript_without_traversing_javascript_calls() {
    let source =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/test-plan/cargo-scoped-ts");
    let fixture = crate::test_support::materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();
    let mut args = framework_args(&root, TestFramework::Cargo);
    args.changed_file = vec![root.join("web/data.ts")];
    let request = PreparedTestPlanRequest::prepare(&args).unwrap();
    let plan = crate::tests::plan::generate_plan_with_prepared(&args, &request, None).unwrap();
    assert!(!plan.fallback_triggered);
    assert_eq!(plan.selected_tests.len(), 1);
    assert_eq!(plan.selected_tests[0].test_file, "src/lib.rs");
}

#[test]
fn cargo_scoped_and_repository_plans_skip_build_output_warning_without_import_facts() {
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/cargo-build-output-warning");
    let fixture = crate::test_support::materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();
    crate::test_support::git_init(&root);
    crate::test_support::git_commit_all(&root, "init");

    let mut scoped = framework_args(&root, TestFramework::Cargo);
    scoped.changed_file = vec![root.join("web/catalog.ts")];
    let scoped_request = PreparedTestPlanRequest::prepare(&scoped).unwrap();
    let scoped_plan =
        crate::tests::plan::generate_plan_with_prepared(&scoped, &scoped_request, None).unwrap();
    assert!(!scoped_plan.fallback_triggered);
    assert_eq!(scoped_plan.selected_tests.len(), 1);
    assert_eq!(scoped_plan.selected_tests[0].test_file, "src/lib.rs");
    assert!(
        scoped_plan.warnings.is_empty(),
        "{:#?}",
        scoped_plan.warnings
    );

    let mut repo_only = scoped.clone();
    repo_only.config = Some(root.join("repo-only.yml"));
    let repo_request = PreparedTestPlanRequest::prepare(&repo_only).unwrap();
    let repo_plan =
        crate::tests::plan::generate_plan_with_prepared(&repo_only, &repo_request, None).unwrap();
    assert!(!repo_plan.fallback_triggered);
    assert_eq!(repo_plan.selected_tests.len(), 1);
    assert_eq!(repo_plan.selected_tests[0].test_file, "src/lib.rs");
    assert!(repo_plan.warnings.is_empty(), "{:#?}", repo_plan.warnings);

    let mut vitest = framework_args(&root, TestFramework::Vitest);
    vitest.changed_file = vec![root.join("web/catalog.ts")];
    let vitest_request = PreparedTestPlanRequest::prepare(&vitest).unwrap();
    let vitest_plan =
        crate::tests::plan::generate_plan_with_prepared(&vitest, &vitest_request, None).unwrap();
    assert!(
        vitest_plan
            .warnings
            .iter()
            .any(|warning| warning.r#type == "build-output-imports-skipped"),
        "{:#?}",
        vitest_plan.warnings
    );
}
