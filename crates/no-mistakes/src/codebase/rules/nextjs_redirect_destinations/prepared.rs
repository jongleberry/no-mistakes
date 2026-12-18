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

    #[doc(hidden)]
    pub fn for_request(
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
            resolver: ScopedImportResolver::new_in_session(catalog, &paths, session),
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

/// Compatibility entrypoints own missing preparation; engines only borrow it.
pub(crate) fn with_standalone<T>(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    sources: &SourceStore,
    run: impl FnOnce(&PreparedConfigResolver<'_>) -> anyhow::Result<T>,
) -> anyhow::Result<T> {
    let mut roots = vec![root.to_path_buf()];
    roots.extend(super::configured_project_roots(root, config));
    roots.extend(super::super::postgres_sql_statement_policy::manifest_project_roots(root, config));
    roots.sort();
    roots.dedup();
    // Match the ordinary session/catalog's tolerant workspace projection;
    // unrelated malformed manifests must not block config extraction.
    let workspace = crate::codebase::package_analysis::load_indexed_from_source_store(root, sources)
        .unwrap_or_default();
    let visible = super::super::postgres_sql_statement_policy::needs_manifest_imports(config)
        .then(|| sources.inventory().paths());
    let catalog = TsConfigCatalog::from_visible_and_sources_with_workspace(
        root, &roots, visible.as_deref().map_or(files, Vec::as_slice), sources, &workspace,
    );
    let session = AnalysisSession::new(crate::diagnostics::current());
    let resolver = PreparedConfigResolver::for_request(&catalog, files, &session, config, || {
        (sources.inventory().paths(), Arc::new(workspace))
    }).expect("standalone config resolver requires a configured consumer");
    run(&resolver)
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
