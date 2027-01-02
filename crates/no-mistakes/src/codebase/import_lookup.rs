//! The one answer to "which file does this import name?" behind `react usages`,
//! `react analyze`, `react check`, `fetches`, the `react-render` edges and the
//! Playwright route index.

use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::dependencies::graph::GraphFiles;
use crate::codebase::package_analysis::load_indexed_from_source_store;
use crate::codebase::ts_resolver::{ImportResolution, ScopedImportResolver, TsConfigCatalog};
use crate::codebase::ts_source::SourceStore;
use crate::codebase::workspace_resolution::IndexedWorkspaceMap;
use anyhow::Result;
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub(crate) const SOURCE_EXTENSIONS: [&str; 8] =
    ["ts", "tsx", "js", "jsx", "mts", "cts", "mjs", "cjs"];

/// The source file `specifier` names when `from` imports it at runtime: a
/// relative path, a tsconfig `paths` or `baseUrl` alias, or a workspace
/// package. `None` for an npm package, a missing file and a non-source file.
pub(crate) fn source_import(
    resolver: &dyn ImportResolution,
    workspace: &IndexedWorkspaceMap,
    files: &GraphFiles,
    specifier: &str,
    from: &Path,
) -> Option<PathBuf> {
    let kind = no_mistakes_ts_facts::extract::ImportKind::Static;
    resolver
        .classify_import(specifier, from, workspace, files, kind)
        .visible_load_path(kind, files)
        .and_then(|path| files.visible_path(path))
        .filter(|path| {
            path.extension()
                .and_then(|extension| extension.to_str())
                .is_some_and(|extension| SOURCE_EXTENSIONS.contains(&extension))
        })
        .map(Path::to_path_buf)
}

/// What a request already holds to resolve imports.
pub struct ImportInputs<'a> {
    pub catalog: &'a TsConfigCatalog,
    /// The files an import may resolve to, built once for the request.
    pub files: &'a GraphFiles,
    pub workspace: &'a IndexedWorkspaceMap,
    pub session: &'a AnalysisSession,
}

impl ImportInputs<'_> {
    pub(crate) fn lookup(&self) -> ImportLookup<'_> {
        ImportLookup::new(self.catalog, self.files, self.workspace, self.session)
    }
}

/// The tsconfig catalog, when already discovered, and the workspace of a request.
#[doc(hidden)]
pub type PreparedImportParts = (Option<Arc<TsConfigCatalog>>, Arc<IndexedWorkspaceMap>);

/// The resolver inputs of a command that prepared none before it started.
pub struct ImportSources {
    catalog: Arc<TsConfigCatalog>,
    files: GraphFiles,
    workspace: Arc<IndexedWorkspaceMap>,
}

impl ImportSources {
    /// Discover the tsconfig of each importing file under `root`, or use
    /// `tsconfig` for all of them.
    pub fn from_visible(
        root: &Path,
        visible_paths: &[PathBuf],
        session: &AnalysisSession,
        tsconfig: Option<&Path>,
    ) -> Result<Self> {
        let dataset = session.dataset(root);
        let workspace = dataset.workspace();
        let catalog = match tsconfig {
            None => TsConfigCatalog::from_visible_and_sources_with_workspace(
                root,
                &[root.to_path_buf()],
                visible_paths,
                &dataset.sources_for(root),
                &workspace,
            ),
            Some(path) => {
                let forced = session.tsconfig(root, Some(path))?;
                let path = crate::config::resolve(root, path);
                TsConfigCatalog::forced(
                    root,
                    (*forced).clone(),
                    Some(crate::codebase::ts_resolver::normalize_path(&path)),
                )
            }
        };
        Ok(Self {
            catalog: Arc::new(catalog),
            files: file_list(visible_paths),
            workspace,
        })
    }

    /// Borrow a request's file list and sources, listing no files again.
    pub(crate) fn from_prepared(
        root: &Path,
        visible_paths: &[PathBuf],
        sources: &SourceStore,
        prepared: Option<PreparedImportParts>,
    ) -> Self {
        let (catalog, workspace) = prepared.unwrap_or_else(|| {
            let workspace = load_indexed_from_source_store(root, sources);
            (None, Arc::new(workspace.unwrap_or_default()))
        });
        let catalog = catalog.unwrap_or_else(|| {
            Arc::new(TsConfigCatalog::from_visible_and_sources_with_workspace(
                root,
                &[root.to_path_buf()],
                visible_paths,
                sources,
                &workspace,
            ))
        });
        Self {
            catalog,
            files: file_list(visible_paths),
            workspace,
        }
    }

    /// The same inputs, for a pipeline that takes a prepared request's.
    #[doc(hidden)]
    pub fn inputs<'a>(&'a self, session: &'a AnalysisSession) -> ImportInputs<'a> {
        ImportInputs {
            catalog: &self.catalog,
            files: &self.files,
            workspace: &self.workspace,
            session,
        }
    }

    pub fn lookup<'a>(&'a self, session: &'a AnalysisSession) -> ImportLookup<'a> {
        ImportLookup::new(&self.catalog, &self.files, &self.workspace, session)
    }
}

/// [`source_import`] with the request's resolver.
pub struct ImportLookup<'a> {
    resolver: ScopedImportResolver<'a>,
    workspace: &'a IndexedWorkspaceMap,
    files: &'a GraphFiles,
}

impl<'a> ImportLookup<'a> {
    fn new(
        catalog: &'a TsConfigCatalog,
        files: &'a GraphFiles,
        workspace: &'a IndexedWorkspaceMap,
        session: &'a AnalysisSession,
    ) -> Self {
        Self {
            resolver: ScopedImportResolver::new_in_session(catalog, files, session),
            workspace,
            files,
        }
    }

    pub(crate) fn module(&self, specifier: &str, from: &Path) -> Option<PathBuf> {
        source_import(&self.resolver, self.workspace, self.files, specifier, from)
    }
}

/// The files an import may resolve to, for a request that prepared no list.
#[doc(hidden)]
pub fn file_list(visible_paths: &[PathBuf]) -> GraphFiles {
    GraphFiles::from_files(
        visible_paths
            .iter()
            .map(|path| crate::codebase::ts_resolver::normalize_path(path))
            .collect(),
    )
}
