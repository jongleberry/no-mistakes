use super::*;
use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::dependencies::extract::{ExtractedImport, ImportKind};
use crate::codebase::dependencies::graph::GraphBuildPlan;
use crate::codebase::dependencies::{
    collect_and_filter_entries_shared, Direction, SharedTraversalContext, TraverseArgs,
    TraverseProjection,
};
use crate::codebase::ts_resolver::TsConfig;
use crate::codebase::ts_source::facts::TsFileFacts;
use crate::codebase::workspace_resolution::IndexedWorkspaceMap;
use crate::diagnostics::InvocationObserver;
use std::path::{Path, PathBuf};
use std::sync::Arc;

fn import_spec(specifier: &str) -> ExtractedImport {
    ExtractedImport {
        specifier: specifier.to_string(),
        kind: ImportKind::Static,
        line: 1,
        function_scope: None,
        function_scope_id: None,
        side_effect_only: true,
        re_export: false,
        runtime_reachable: false,
        mixed_type_and_value: false,
        computed: false,
    }
}

#[test]
fn absolute_specifiers_count_only_tracked_extension_and_index_targets() {
    let root = Path::new("/repo");
    let importer = root.join("src/entry.ts");
    let tracked_file = root.join("dist/tracked.ts");
    let tracked_index = root.join("dist/pkg/index.ts");
    let unrelated = root.join("dist/unrelated.ts");
    let visible_paths = Arc::new(vec![
        importer.clone(),
        tracked_file,
        tracked_index,
        unrelated,
    ]);
    let mut graph_files = GraphFiles::from_files(vec![importer.clone()]);
    graph_files.set_deferred_skipped_candidates(root, visible_paths, Vec::new(), false);

    let tsconfig = TsConfig::default();
    let workspace = IndexedWorkspaceMap::default();
    let session = AnalysisSession::disabled();
    let probe = OmittedBuildOutputProbe {
        tsconfig: &tsconfig,
        tsconfig_catalog: None,
        workspace: &workspace,
        import_resolution_cache: None,
        session: &session,
    };

    let count_for = |specs: &[&str]| {
        let facts = TsFileFacts {
            imports: specs.iter().map(|s| import_spec(s)).collect(),
            ..Default::default()
        };
        graph_files.count_omitted_build_output_imports([importer.as_path()], &probe, |_, visit| {
            visit(&facts);
        })
    };

    assert_eq!(count_for(&["/repo/dist/tracked"]), 1);
    assert_eq!(count_for(&["/repo/dist/pkg"]), 1);
    assert_eq!(count_for(&["/repo/dist/missing", "/repo/dist/ignored"]), 0);
    assert_eq!(
        count_for(&[
            "/repo/dist/tracked",
            "/repo/dist/pkg",
            "/repo/dist/missing",
            "/repo/dist/ignored",
        ]),
        2
    );
}

#[test]
fn counting_omitted_targets_reads_no_files_under_dist() {
    let source = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/imported-skipped-files-untracked-targets/fixture");
    let copy = crate::test_support::materialize_saved_fixture(&source);
    let root = crate::codebase::ts_resolver::normalize_path(&copy.path().canonicalize().unwrap());
    crate::test_support::git_init(&root);
    crate::test_support::git_add_all(&root);

    let observer = InvocationObserver::new(true);
    let session = AnalysisSession::new(Some(observer.clone()));
    let mut shared = SharedTraversalContext::prepare_with_session(
        root.clone(),
        None,
        None,
        GraphBuildPlan::all().with_symbols(true),
        session,
    )
    .unwrap();
    let args = TraverseArgs {
        files: vec![PathBuf::from("src/tracked-targets.ts")],
        file_symbols: Vec::new(),
        file_entrypoints_are_structured: Vec::new(),
        root: Some(root.clone()),
        tsconfig: None,
        depth: None,
        filters: Vec::new(),
        target_modules: Vec::new(),
        tests: Vec::new(),
        relationships: Vec::new(),
        include_symbols: false,
        format: Some(crate::cli::Format::Json),
        json: false,
        candidate_include: Vec::new(),
        candidate_exclude: Vec::new(),
        projection: TraverseProjection::Graph,
        timings: false,
    };

    crate::ast::begin_parse_count(&root);
    let result =
        collect_and_filter_entries_shared(&args, Direction::Deps, &root, &mut shared).unwrap();
    let counts = crate::ast::finish_parse_count(&root);

    assert!(counts.keys().all(|path| {
        let rel = crate::codebase::ts_source::relative_slash_path(&root, path);
        !rel.contains("dist/")
    }), "{counts:?}");
    assert!(!observer
        .snapshot()
        .work
        .contains_key("graph.skipped_tier_builds"));
    assert_eq!(result.diagnostics.len(), 1);
    assert!(result.diagnostics[0].detail.starts_with("4 imports "));
}

#[test]
fn build_folder_importer_follows_tracked_sibling_when_enabled() {
    let source = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/imported-skipped-files-build-sibling/fixture");
    let copy = crate::test_support::materialize_saved_fixture(&source);
    let root = crate::codebase::ts_resolver::normalize_path(&copy.path().canonicalize().unwrap());
    crate::test_support::git_init(&root);
    crate::test_support::git_add_all(&root);

    let config = root.join("follow-build-output.yml");
    let session = AnalysisSession::disabled();
    let mut shared = SharedTraversalContext::prepare_with_session(
        root.clone(),
        None,
        Some(&config),
        GraphBuildPlan::all().with_symbols(true),
        session,
    )
    .unwrap();
    let args = TraverseArgs {
        files: vec![PathBuf::from("src/build/index.ts")],
        file_symbols: Vec::new(),
        file_entrypoints_are_structured: Vec::new(),
        root: Some(root.clone()),
        tsconfig: None,
        depth: None,
        filters: Vec::new(),
        target_modules: Vec::new(),
        tests: Vec::new(),
        relationships: Vec::new(),
        include_symbols: false,
        format: Some(crate::cli::Format::Json),
        json: false,
        candidate_include: Vec::new(),
        candidate_exclude: Vec::new(),
        projection: TraverseProjection::Graph,
        timings: false,
    };

    let result =
        collect_and_filter_entries_shared(&args, Direction::Deps, &root, &mut shared).unwrap();
    let paths: Vec<String> = result
        .file_paths()
        .map(|path| crate::codebase::ts_source::relative_slash_path(&root, path))
        .collect();
    assert_eq!(paths, vec!["src/build/helper.ts"]);
    assert!(result.diagnostics.is_empty(), "{:?}", result.diagnostics);
}
