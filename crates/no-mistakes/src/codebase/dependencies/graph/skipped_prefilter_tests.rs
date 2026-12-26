use crate::cli::Format;
use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::dependencies::graph::GraphBuildPlan;
use crate::codebase::dependencies::{
    collect_and_filter_entries_shared, Direction, SharedTraversalContext, TraverseArgs,
    TraverseProjection,
};
use crate::codebase::queries::importers::{run_json, ImportersArgs};
use crate::codebase::ts_resolver::TsConfigCatalog;
use crate::codebase::ts_source::facts::{collect_ts_facts_with_context_sources_and_session, TsFactContext, TsFactMap, TsFactPlan};
use crate::codebase::ts_source::{discover_files_from_visible, FileInventory, SourceStore, VisiblePathSnapshot};
use crate::codebase::workspace_resolution::IndexedWorkspaceMap;
use crate::diagnostics::InvocationObserver;
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub(super) fn repository(name: &str) -> (tempfile::TempDir, PathBuf) {
    let source = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis")
        .join(name)
        .join("fixture");
    let copy = crate::test_support::materialize_saved_fixture(&source);
    let root = crate::codebase::ts_resolver::normalize_path(&copy.path().canonicalize().unwrap());
    crate::test_support::git_init(&root);
    crate::test_support::git_add_all(&root);
    (copy, root)
}

pub(super) fn context(root: &Path) -> (SharedTraversalContext, Arc<InvocationObserver>) {
    let observer = InvocationObserver::new(true);
    let session = AnalysisSession::new(Some(observer.clone()));
    let shared = SharedTraversalContext::prepare_covering_with_session(
        root.to_path_buf(),
        None,
        None,
        GraphBuildPlan::all().with_symbols(true),
        session,
    )
    .unwrap();
    (shared, observer)
}

pub(super) fn args(root: &Path, entry: &str) -> TraverseArgs {
    TraverseArgs {
        files: vec![PathBuf::from(entry)],
        file_symbols: Vec::new(),
        file_entrypoints_are_structured: Vec::new(),
        root: Some(root.to_path_buf()),
        tsconfig: None,
        depth: None,
        filters: Vec::new(),
        target_modules: Vec::new(),
        tests: Vec::new(),
        relationships: Vec::new(),
        include_symbols: false,
        format: Some(Format::Json),
        json: false,
        candidate_include: Vec::new(),
        candidate_exclude: Vec::new(),
        projection: TraverseProjection::Graph,
        timings: false,
    }
}

pub(super) fn rels(
    root: &Path,
    result: &crate::codebase::dependencies::TraversalResult,
) -> Vec<String> {
    result
        .entries
        .iter()
        .filter_map(|entry| entry.node.as_file())
        .map(|path| crate::codebase::ts_source::relative_slash_path(root, path))
        .collect()
}

pub(super) type PreparedReverse = (
    super::GraphFiles,
    TsConfigCatalog,
    IndexedWorkspaceMap,
    SourceStore,
    TsFactMap,
    Arc<InvocationObserver>,
    Arc<AnalysisSession>,
);

pub(super) fn prepare_reverse_files(root: &Path) -> PreparedReverse {
    let observer = InvocationObserver::new(true);
    let session = AnalysisSession::new(Some(observer.clone()));
    let root_paths = VisiblePathSnapshot::new(root).paths_for(root);
    let all = discover_files_from_visible(root, &[], &root_paths);
    let mut files =
        super::GraphFiles::from_files_with_resource_candidates(all, root_paths.as_ref().clone());
    files.set_deferred_skipped_candidates(root, Arc::clone(&root_paths), Vec::new(), true);
    let sources = SourceStore::new(Arc::new(FileInventory::from_paths(&root_paths)));
    let workspace = IndexedWorkspaceMap::default();
    let catalog = TsConfigCatalog::from_visible_and_sources_covering(
        root,
        std::slice::from_ref(&root.to_path_buf()),
        &root_paths,
        &sources,
    );
    let facts = collect_ts_facts_with_context_sources_and_session(
        &session,
        files.indexable(),
        TsFactPlan::imports_and_symbols(),
        &TsFactContext::default(),
        &sources,
    );
    (files, catalog, workspace, sources, facts, observer, session)
}

#[test]
fn clean_skipped_tsconfig_does_not_build_tier_or_double_unresolved() {
    let (_copy, root) = repository("skipped-prefilter-tsconfig-scope-clean");
    for (direction, entry) in [
        (Direction::Dependents, "src/core.ts"),
        (Direction::Deps, "src/entry.ts"),
    ] {
        let (mut shared, observer) = context(&root);
        let result = collect_and_filter_entries_shared(
            &args(&root, entry),
            direction,
            &root,
            &mut shared,
        )
        .unwrap();
        let work = observer.snapshot().work;
        assert!(!work.contains_key("graph.skipped_tier_builds"), "{direction:?}: {work:?}");
        assert!(!work.contains_key("graph.skipped_files_admitted"), "{direction:?}: {work:?}");
        assert_eq!(work.get("resolver.visible_normalizations").copied(), Some(1), "{direction:?}: {work:?}");
        assert!(result.diagnostics.is_empty(), "{:?}", result.diagnostics);
    }
    let (files, catalog, workspace, _sources, facts, observer, session) =
        prepare_reverse_files(&root);
    let ordinary_count = files.indexable().len() as u64;
    let candidates = files.collect_skipped_import_candidate_files(
        &super::SkippedImportProbe {
            tsconfig: catalog.config_for(&root.join("src/core.ts")),
            tsconfig_catalog: Some(&catalog),
            workspace: &workspace,
            import_resolution_cache: None,
            session: &session,
        },
        &facts,
    );
    assert!(candidates.is_empty(), "{candidates:?}");
    let work = observer.snapshot().work;
    assert_eq!(work["graph.skipped_import_probes"], ordinary_count);
    assert!(!work.contains_key("graph.skipped_tier_builds"));
    let json: serde_json::Value = serde_json::from_str(
        &run_json(ImportersArgs {
            file: PathBuf::from("src/core.ts"),
            tests: false,
            root: Some(root.clone()),
            tsconfig: None,
            format: Some(Format::Json),
            json: true,
        })
        .unwrap(),
    )
    .unwrap();
    assert_eq!(json["partial"], false);
    assert_eq!(json["incompleteFiles"], serde_json::json!([]));
}

#[test]
fn active_dir_fast_path_skips_ordinary_files_outside_active_tsconfig_dirs() {
    let (_copy, root) = repository("skipped-prefilter-tsconfig-scope-active");
    let (_files, catalog, workspace, _sources, _facts, _observer, session) =
        prepare_reverse_files(&root);
    let filter = super::SkippedPreFilter::new(
        &root,
        super::admittable_dir_bit("fixtures"),
        catalog.config_for(&root.join("src/core.ts")),
        Some(&catalog),
        &session,
    );
    let mut rule = None;
    assert!(!filter.specifier_may_target_skipped(
        "react",
        &root.join("src/consumer.ts"),
        false,
        Some(&workspace),
        &mut rule,
    ));
    assert!(rule.is_some() && rule.unwrap().is_none());
    let mut active_rule = None;
    assert!(filter.specifier_may_target_skipped(
        "unused",
        &root.join("fixtures/demo-app/helper.ts"),
        true,
        Some(&workspace),
        &mut active_rule,
    ));
    assert!(active_rule.flatten().is_some_and(|r| r.base_url_in_skipped));
}

#[test]
fn referenced_config_limits_skipped_probes_to_possible_owners() {
    let (_copy, root) = repository("skipped-reference-bounds");
    let (files, catalog, workspace, _, facts, _, session) = prepare_reverse_files(&root);
    let config = catalog.config_for(&root.join("elsewhere/reader.ts"));
    let filter = super::SkippedPreFilter::new(
        &root,
        files.candidate_dir_mask(),
        config,
        Some(&catalog),
        &session,
    );
    assert!(!filter.has_unrestricted_active);
    assert!(!super::has_ancestor_in(
        &root.join("elsewhere/reader.ts"),
        &filter.active_dir_set,
    ));
    let mut candidates = files.collect_skipped_import_candidate_files(
        &super::SkippedImportProbe {
            tsconfig: config,
            tsconfig_catalog: Some(&catalog),
            workspace: &workspace,
            import_resolution_cache: None,
            session: &session,
        },
        &facts,
    );
    candidates.sort();
    assert_eq!(
        candidates,
        [root.join("explicit/reader.ts"), root.join("tools/local/reader.ts")]
    );
}

#[test]
fn referenced_config_keeps_unbounded_parent_globs() {
    let (_copy, root) = repository("skipped-reference-wide");
    let (files, catalog, _, _, _, _, session) = prepare_reverse_files(&root);
    let importer = root.join("src/reader.ts");
    let config = catalog.config_for(&importer);
    let filter = super::SkippedPreFilter::new(
        &root,
        files.candidate_dir_mask(),
        config,
        Some(&catalog),
        &session,
    );
    assert!(filter.has_unrestricted_active);
    assert!(filter.specifier_may_target_skipped("@grove/leaf", &importer, false, None, &mut None));
}
