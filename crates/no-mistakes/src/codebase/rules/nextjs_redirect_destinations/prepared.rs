use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::ts_resolver::{ScopedImportResolver, TsConfigCatalog};
use crate::codebase::ts_source::SourceStore;
use crate::config::v2::NoMistakesConfig;
use crate::codebase::ts_resolver::{ImportResolverFacade, WorkspaceFallbackResolver};
use crate::codebase::workspaces::IndexedWorkspaceMap;
use std::sync::Arc;
use std::path::{Path, PathBuf};

/// Borrowed ordinary project projection, prepared by the request boundary.
#[doc(hidden)]
pub struct PreparedConfigResolver<'a> {
    resolver: ScopedImportResolver<'a>,
    workspace: Option<Arc<IndexedWorkspaceMap>>,
    next: Option<ScopedImportResolver<'a>>,
}

impl<'a> PreparedConfigResolver<'a> {
    #[doc(hidden)]
    pub fn new(
        catalog: &'a TsConfigCatalog,
        files: &[PathBuf],
        session: &'a AnalysisSession,
    ) -> Self {
        let visible: crate::fx::PathSet = files.iter().cloned().collect();
        Self {
            workspace: None,
            next: None,
            resolver: ScopedImportResolver::new_in_session(catalog, &visible, session),
        }
    }

    /// Prepare extra project ownership only for manifest imports. Ordinary
    /// consumers retain the original catalog even when both rules are enabled.
    #[doc(hidden)]
    pub fn manifest_catalog(
        root: &Path,
        config: &NoMistakesConfig,
        ordinary: &TsConfigCatalog,
        sources: &SourceStore,
        ordinary_roots: impl FnOnce() -> Vec<PathBuf>,
        workspace: impl FnOnce() -> Arc<IndexedWorkspaceMap>,
        paths: impl Fn(&Path) -> Arc<Vec<PathBuf>>,
    ) -> Option<TsConfigCatalog> {
        if ordinary.is_forced() {
            return None;
        }
        let mut roots = super::super::postgres_sql_statement_policy::manifest_project_roots(root, config);
        roots.retain(|project| project != root);
        if roots.is_empty() {
            return None;
        }
        let visible = super::prepared_manifest_inputs::visible_paths(root, config, &paths);
        // A failed config still blocks parent aliases. Seed the original
        // candidates, including those that did not load successfully.
        roots.extend(ordinary_roots());
        Some(TsConfigCatalog::from_visible_and_sources_with_workspace(
            root, &roots, &visible, sources, &workspace(),
        ))
    }

    #[doc(hidden)]
    pub fn for_request(
        manifest_catalog: Option<&'a TsConfigCatalog>,
        catalog: &'a TsConfigCatalog,
        files: &[PathBuf],
        session: &'a AnalysisSession,
        config: &NoMistakesConfig,
        manifest_inputs: impl FnOnce() -> (Arc<Vec<PathBuf>>, Arc<IndexedWorkspaceMap>),
    ) -> Option<Self> {
        let next = config.rule_configured(super::RULE_ID);
        if !super::super::postgres_sql_statement_policy::needs_manifest_imports(config) {
            return next.then(|| Self::new(catalog, files, session));
        }
        let (visible, workspace) = manifest_inputs();
        // The snapshot includes skipped directories, while discovery can add
        // explicitly included sibling projects outside the request root.
        let paths: crate::fx::PathSet = visible.iter().chain(files).cloned().collect();
        Some(Self {
            resolver: ScopedImportResolver::new_in_session(manifest_catalog.unwrap_or(catalog), &paths, session),
            workspace: Some(workspace),
            next: next.then(|| Self::new(catalog, files, session).resolver),
        })
    }

    pub(crate) fn imports(&self) -> Option<WorkspaceFallbackResolver<'_>> {
        Some(WorkspaceFallbackResolver::new(
            &self.resolver,
            self.workspace.as_deref()?,
            self.resolver.visible_files()?,
        ))
    }

    pub(super) fn resolve_alias(&self, specifier: &str, from: &Path) -> Option<Option<PathBuf>> {
        self.next.as_ref().unwrap_or(&self.resolver).resolve_path_alias(specifier, from)
    }
}

struct PreparedRequest<'a> {
    root: &'a Path,
    config: &'a NoMistakesConfig,
    files: &'a [PathBuf],
    sources: &'a SourceStore,
}

fn with_prepared<T>(
    request: PreparedRequest<'_>,
    paths: impl Fn(&Path) -> Arc<Vec<PathBuf>>,
    catalog_uses_visible: bool,
    requirement: &'static str,
    run: impl FnOnce(&PreparedConfigResolver<'_>) -> anyhow::Result<T>,
) -> anyhow::Result<T> {
    let PreparedRequest {
        root,
        config,
        files,
        sources,
    } = request;
    let mut roots = vec![root.to_path_buf()];
    roots.extend(super::configured_project_roots(root, config));
    roots.sort();
    roots.dedup();
    // Match the ordinary session/catalog's tolerant workspace projection;
    // unrelated malformed manifests must not block config extraction.
    let workspace = crate::codebase::package_analysis::load_indexed_from_source_store(root, sources)
        .unwrap_or_default();
    let workspace = Arc::new(workspace);
    let (visible, manifest_workspace) = super::prepared_manifest_inputs::manifest_inputs(
        root,
        config,
        Arc::clone(&workspace),
        sources,
        &paths,
    );
    let catalog_files = if catalog_uses_visible { visible.as_ref() } else { files };
    let catalog = TsConfigCatalog::from_visible_and_sources_with_workspace(
        root, &roots, catalog_files, sources, &workspace,
    );
    let session = AnalysisSession::new(crate::diagnostics::current());
    let manifests = PreparedConfigResolver::manifest_catalog(
        root, config, &catalog, sources, || roots, || Arc::clone(&workspace), &paths,
    );
    let resolver = PreparedConfigResolver::for_request(
        manifests.as_ref(), &catalog, files, &session, config,
        || (visible, manifest_workspace),
    ).expect(requirement);
    run(&resolver)
}

/// Prepare the compatibility resolver from the request's already discovered
/// snapshot, including configured sibling projects outside the request root.
pub(crate) fn with_visible_snapshot<T>(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    snapshot: &crate::codebase::ts_source::VisiblePathSnapshot,
    sources: &SourceStore,
    run: impl FnOnce(&PreparedConfigResolver<'_>) -> anyhow::Result<T>,
) -> anyhow::Result<T> {
    with_prepared(
        PreparedRequest {
            root,
            config,
            files,
            sources,
        },
        |path| snapshot.paths_for(path),
        true,
        "snapshot config resolver requires a configured consumer",
        run,
    )
}

/// Compatibility entrypoints own missing preparation; engines only borrow it.
pub(crate) fn with_standalone<T>(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    sources: &SourceStore,
    run: impl FnOnce(&PreparedConfigResolver<'_>) -> anyhow::Result<T>,
) -> anyhow::Result<T> {
    with_prepared(
        PreparedRequest {
            root,
            config,
            files,
            sources,
        },
        |_| sources.inventory().paths(),
        false,
        "standalone config resolver requires a configured consumer",
        run,
    )
}

impl no_mistakes_playwright::nextjs_redirect_destinations::AliasResolver
    for PreparedConfigResolver<'_>
{
    fn resolve_alias(
        &self,
        specifier: &str,
        from: &std::path::Path,
    ) -> Option<Option<std::path::PathBuf>> {
        self.resolve_alias(specifier, from)
    }
}
