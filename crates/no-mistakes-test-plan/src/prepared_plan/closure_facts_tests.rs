use super::super::{
    closure_edges::{initial_frontier, ClosureFiles, ClosureScope},
    tests::framework_args,
    PreparedTestPlanRequest,
};
use super::collect_ts_closure_facts;
use no_mistakes_core::codebase::analysis_session::AnalysisSession;
use no_mistakes_core::codebase::dependencies::graph::{
    ts_fact_plan_and_context_for_plan_with_prepared, GraphFiles, TsFactLookup,
};
use no_mistakes_core::codebase::ts_resolver::ImportResolutionCache;
use no_mistakes_core::tests::TestFramework;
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
    let fixture = no_mistakes_core::test_support::materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();
    no_mistakes_core::test_support::git_init(&root);
    no_mistakes_core::test_support::git_commit_all(&root, "init");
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
    let resolver = no_mistakes_core::codebase::ts_resolver::ScopedImportResolver::new_in_session(
        &request.tsconfig_catalog,
        &discovery_lookup,
        session.as_ref(),
    )
    .with_shared_cache(&import_cache);
    let explicit_set: no_mistakes_core::fx::PathSet = request
        .seed_inventory
        .explicit_inputs
        .iter()
        .cloned()
        .collect();
    let mut files = ClosureFiles {
        included: request.seed_inventory.seed_files.iter().cloned().collect(),
        paths: request.seed_inventory.seed_files.clone(),
        ..Default::default()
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
            emitted_sources: &no_mistakes_core::fx::fx_map(),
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
        .map(|path| no_mistakes_core::codebase::ts_source::relative_slash_path(root, path))
        .collect()
}

#[test]
fn broad_scope_parses_discovery_once_without_widening_closure() {
    let (_fixture, request) = broad_request(Vec::new());
    let observer = no_mistakes_core::diagnostics::InvocationObserver::new(true);
    let outcome = no_mistakes_core::diagnostics::with_observer(Some(Arc::clone(&observer)), || {
        collect_for(&request)
    });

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
    let observer = no_mistakes_core::diagnostics::InvocationObserver::new(true);
    let outcome = no_mistakes_core::diagnostics::with_observer(Some(Arc::clone(&observer)), || {
        collect_for(&request)
    });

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
fn cargo_keeps_embedded_typescript_and_read_policy_without_collecting_js_facts() {
    let source =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/test-plan/cargo-scoped-ts");
    let fixture = no_mistakes_core::test_support::materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();
    let resource = root.join("web/data.ts");
    for scoped in [true, false] {
        let mut args = framework_args(&root, TestFramework::Cargo);
        args.changed_file = vec![resource.clone()];
        if !scoped {
            args.config = Some(root.join("repo-only.yml"));
        }
        let request = PreparedTestPlanRequest::prepare(&args).unwrap();
        assert_eq!(request.seed_inventory.needs_import_closure, scoped);
        let observer = no_mistakes_core::diagnostics::InvocationObserver::new(true);
        let graph =
            no_mistakes_core::diagnostics::with_observer(Some(Arc::clone(&observer)), || {
                request.graph().unwrap()
            });
        assert!(graph.contains_file(&resource));
        assert_eq!(request.sources.skipped_source(&resource), !scoped);
        assert_eq!(
            observer
                .snapshot()
                .work
                .get("ts_facts.files")
                .copied()
                .unwrap_or(0),
            0
        );
    }
}
