use super::PlaywrightModuleResolution;
use std::sync::atomic::Ordering;
use std::sync::Arc;

impl PlaywrightModuleResolution {
    pub(crate) fn catalog_instrumentation(&self) -> Option<(bool, usize, usize, usize)> {
        self.catalog_resolver.as_ref().map(|catalog| {
            (
                Arc::ptr_eq(&self.remapper, &catalog.universe),
                catalog.scope_selections.load(Ordering::Relaxed),
                catalog.scope_builds.load(Ordering::Relaxed),
                catalog.classifications.classification_count(),
            )
        })
    }
}

#[test]
fn flow_and_graph_share_classifications_for_the_same_visible_imports() {
    use crate::codebase::analysis_session::AnalysisSession;
    use crate::codebase::dependencies::graph::GraphFiles;
    use crate::codebase::ts_resolver::{normalize_path, ImportResolution, ProjectImportResolver};
    use no_mistakes_invocation::RepoPath;
    use std::path::Path;

    let root = normalize_path(&RepoPath::resolve_os_path(
        Path::new(env!("CARGO_MANIFEST_DIR")),
        "../../test-cases/check-runner/playwright-test-flow/fixture",
    ));
    let importer = RepoPath::resolve_os_path(&root, "e2e/derived-receivers.spec.ts");
    let support = RepoPath::resolve_os_path(&root, "support/start-navigation.ts");
    let specifier = "../support/start-navigation";
    let visible = vec![importer.clone(), support.clone()];
    let snapshot = crate::codebase::ts_source::VisiblePathSnapshot::new(&root);
    let sources = snapshot.source_store_for(&root);
    let catalog = Arc::new(
        crate::codebase::ts_resolver::TsConfigCatalog::from_visible_and_sources(
            &root,
            std::slice::from_ref(&root),
            &visible,
            &sources,
        ),
    );
    let workspace = Arc::new(crate::codebase::workspaces::IndexedWorkspaceMap::default());
    let resolution = PlaywrightModuleResolution::with_catalog(
        Arc::clone(&catalog),
        Arc::clone(&workspace),
        Arc::new(visible.iter().cloned().collect()),
    );
    assert_eq!(
        resolution.support_path(specifier, &importer),
        Some(support.clone())
    );

    let graph_files = GraphFiles::from_files(visible);
    let session = AnalysisSession::new(None);
    let tsconfig = crate::codebase::ts_resolver::TsConfig::default();
    let cache = resolution
        .graph_classifications(&catalog, &workspace, &graph_files)
        .unwrap();
    let graph = ProjectImportResolver::new(
        &tsconfig,
        Some(&catalog),
        &graph_files,
        Some(cache),
        session.as_ref(),
    );
    let target = graph.classify_import(
        specifier,
        &importer,
        &workspace,
        &graph_files,
        crate::codebase::dependencies::extract::ImportKind::Static,
    );
    assert_eq!(target.preferred_path(), Some(support.as_path()));
    assert_eq!(cache.request_count(), 2);
    assert_eq!(cache.classification_count(), 1);

    let narrower = GraphFiles::from_files(vec![importer]);
    assert!(resolution
        .graph_classifications(&catalog, &workspace, &narrower)
        .is_none());
}
