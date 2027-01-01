/// Falls back to workspace package manifests for specifiers the wrapped
/// resolver leaves unresolved, so `@scope/package`, its `exports` subpaths, and
/// package `imports` (`#name`) reach the package source the same way import
/// edges reach it. Canonical call resolution wraps the graph's resolver in this
/// type so call edges, resolved call sites, and callable export resolutions
/// follow the same specifiers as the import graph.
///
/// The workspace map is consulted only when the wrapped resolver returns
/// `None`, and only against the visible-file lookup supplied at construction
/// (the graph's own files, exactly what import classification uses), so a
/// workspace entry outside the graph stays unresolved.
pub struct WorkspaceFallbackResolver<'a> {
    inner: &'a dyn ImportResolverFacade,
    workspace: &'a crate::workspace_resolution::IndexedWorkspaceMap,
    visible: &'a dyn VisiblePathLookup,
    preimages: Option<&'a std::collections::HashMap<PathBuf, PathBuf>>,
}

impl<'a> WorkspaceFallbackResolver<'a> {
    pub fn new(
        inner: &'a dyn ImportResolverFacade,
        workspace: &'a crate::workspace_resolution::IndexedWorkspaceMap,
        visible: &'a dyn VisiblePathLookup,
    ) -> Self {
        Self {
            inner,
            workspace,
            visible,
            preimages: None,
        }
    }

    /// Removed-side plans can resolve both live names and missing import
    /// candidates to recovered source without changing the live catalog.
    pub fn with_preimages(
        mut self,
        paths: &'a std::collections::HashMap<PathBuf, PathBuf>,
    ) -> Self {
        self.preimages = (!paths.is_empty()).then_some(paths);
        self
    }
}

impl WorkspaceFallbackResolver<'_> {
    #[doc(hidden)]
    pub fn emitted_load(&self, importer: &Path, kind: ImportKind) -> ImportKind {
        super::workspace_import_kind(self.inner, self.workspace, importer, kind)
    }

    /// Nearest package manifest `type` for an importing file, when workspace
    /// preparation discovered that manifest.
    #[doc(hidden)]
    pub fn package_type_for_file(&self, importing_file: &Path) -> Option<&str> {
        self.workspace.package_type_for_file(importing_file)
    }
}

impl ImportResolverFacade for WorkspaceFallbackResolver<'_> {
    fn possible_custom_conditions(&self, importer: &Path) -> &[String] {
        self.inner.possible_custom_conditions(importer)
    }

    fn custom_conditions(&self, importer: &Path) -> &[String] {
        self.inner.custom_conditions(importer)
    }

    fn resolve(&self, specifier: &str, importing_file: &Path) -> Option<PathBuf> {
        self.resolve_for_load(specifier, importing_file, ImportKind::Static)
    }

    fn resolve_for_load(
        &self,
        specifier: &str,
        importing_file: &Path,
        kind: ImportKind,
    ) -> Option<PathBuf> {
        let resolved = self
            .inner
            .resolve_for_load(specifier, importing_file, kind)
            .or_else(|| {
                self.inner.workspace_target(
                    self.workspace,
                    specifier,
                    importing_file,
                    self.visible,
                    self.emitted_load(importing_file, kind).into(),
                )
            });
        let Some(paths) = self.preimages else {
            return resolved;
        };
        if let Some(path) = resolved {
            return Some(paths.get(&path).cloned().unwrap_or(path));
        }
        self.resolution_candidates_for_load(specifier, importing_file, kind)
            .into_iter()
            .find_map(|candidate| paths.get(&candidate).cloned())
    }

    fn resolution_candidates(&self, specifier: &str, importing_file: &Path) -> BTreeSet<PathBuf> {
        self.resolution_candidates_for_load(specifier, importing_file, ImportKind::Static)
    }

    fn resolution_candidates_for_load(
        &self,
        specifier: &str,
        importing_file: &Path,
        kind: ImportKind,
    ) -> BTreeSet<PathBuf> {
        let mut candidates =
            self.inner
                .resolution_candidates_for_load(specifier, importing_file, kind);
        if !specifier.starts_with('.') {
            let kind = self.emitted_load(importing_file, kind);
            candidates.extend(self.workspace.resolution_candidates(
                specifier,
                importing_file,
                kind.into(),
                self.inner.custom_conditions(importing_file),
            ));
        }
        candidates
    }

    fn verbatim_module_syntax(&self, importing_file: &Path) -> bool {
        self.inner.verbatim_module_syntax(importing_file)
    }

    fn compiler_module(&self, importing_file: &Path) -> Option<&str> {
        self.inner.compiler_module(importing_file)
    }

    fn visible_files(&self) -> Option<&dyn VisiblePathLookup> {
        self.inner.visible_files()
    }

    fn workspace_visible_files(&self) -> Option<&dyn VisiblePathLookup> {
        Some(self.visible)
    }

    fn classify_import(
        &self,
        specifier: &str,
        importing_file: &Path,
        workspace: &crate::workspace_resolution::IndexedWorkspaceMap,
        visible_files: &dyn VisiblePathLookup,
        kind: ImportKind,
    ) -> ImportClassification {
        self.inner
            .classify_import(specifier, importing_file, workspace, visible_files, kind)
    }

    fn matches_paths_alias(&self, specifier: &str, importing_file: &Path) -> bool {
        self.inner.matches_paths_alias(specifier, importing_file)
    }

    fn matches_only_catchall_paths_alias(&self, specifier: &str, importing_file: &Path) -> bool {
        self.inner
            .matches_only_catchall_paths_alias(specifier, importing_file)
    }

    fn mapped_paths(&self, specifier: &str, importing_file: &Path) -> Vec<PathBuf> {
        self.inner.mapped_paths(specifier, importing_file)
    }

    fn mapped_prefix_paths(&self, prefix: &str, importing_file: &Path) -> Vec<MappedPrefixEntry> {
        self.inner.mapped_prefix_paths(prefix, importing_file)
    }
}
