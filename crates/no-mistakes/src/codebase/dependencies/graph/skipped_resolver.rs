/// Two-step resolver for graph construction over skipped files (see [`SkippedTiers`]).
/// Builds the skipped tier lazily after an import misses `ordinary` and passes [`SkippedPreFilter`].
pub(crate) struct GraphImportResolver<'a> {
    ordinary: crate::codebase::ts_resolver::ProjectImportResolver<'a>,
    skipped: Option<SkippedResolver<'a>>,
}

impl<'a> GraphImportResolver<'a> {
    /// `overlay` replaces the visible files of the first step.
    pub(crate) fn new(
        tsconfig: &'a TsConfig,
        catalog: Option<&'a crate::codebase::ts_resolver::TsConfigCatalog>,
        graph_files: &'a GraphFiles,
        overlay: Option<&'a dyn crate::codebase::ts_resolver::VisiblePathLookup>,
        cache: Option<&'a crate::codebase::ts_resolver::ImportResolutionCache>,
        session: &'a crate::codebase::analysis_session::AnalysisSession,
    ) -> Self {
        Self::build(
            tsconfig,
            catalog,
            graph_files,
            overlay,
            cache,
            session,
            false,
        )
    }

    /// Like [`Self::new`], but also enables lazy two-step resolution whenever
    /// `graph_files` has skipped candidates, probed or not.
    pub(crate) fn new_lazy(
        tsconfig: &'a TsConfig,
        catalog: Option<&'a crate::codebase::ts_resolver::TsConfigCatalog>,
        graph_files: &'a GraphFiles,
        overlay: Option<&'a dyn crate::codebase::ts_resolver::VisiblePathLookup>,
        cache: Option<&'a crate::codebase::ts_resolver::ImportResolutionCache>,
        session: &'a crate::codebase::analysis_session::AnalysisSession,
    ) -> Self {
        Self::build(
            tsconfig,
            catalog,
            graph_files,
            overlay,
            cache,
            session,
            true,
        )
    }

    fn build(
        tsconfig: &'a TsConfig,
        catalog: Option<&'a crate::codebase::ts_resolver::TsConfigCatalog>,
        graph_files: &'a GraphFiles,
        overlay: Option<&'a dyn crate::codebase::ts_resolver::VisiblePathLookup>,
        cache: Option<&'a crate::codebase::ts_resolver::ImportResolutionCache>,
        session: &'a crate::codebase::analysis_session::AnalysisSession,
        allow_unprobed_candidates: bool,
    ) -> Self {
        let enable_skipped = graph_files.active_tiers().is_some()
            || (allow_unprobed_candidates && graph_files.has_skipped_candidates());
        let ordinary_visible: &'a dyn crate::codebase::ts_resolver::VisiblePathLookup =
            match overlay {
                Some(overlay) => overlay,
                None => graph_files.ordinary(),
            };
        let ordinary = crate::codebase::ts_resolver::ProjectImportResolver::new(
            tsconfig,
            catalog,
            ordinary_visible,
            cache,
            session,
        );
        let skipped = enable_skipped.then(|| {
            SkippedResolver::new(tsconfig, catalog, graph_files, ordinary_visible, session)
        });
        Self { ordinary, skipped }
    }
}

impl ImportResolution for GraphImportResolver<'_> {
    fn resolve(&self, specifier: &str, importing_file: &Path) -> Option<PathBuf> {
        self.ordinary
            .resolve(specifier, importing_file)
            .or_else(|| {
                let (resolver, _) = self.skipped.as_ref()?.second_for(
                    specifier,
                    importing_file,
                    &self.ordinary,
                    None,
                )?;
                resolver.resolve(specifier, importing_file)
            })
    }

    fn classify_import(
        &self,
        specifier: &str,
        importing_file: &Path,
        workspace: &crate::codebase::workspace_resolution::IndexedWorkspaceMap,
        visible_files: &dyn crate::codebase::ts_resolver::VisiblePathLookup,
        kind: ImportKind,
    ) -> crate::codebase::ts_resolver::ImportClassification {
        let Some(skipped) = &self.skipped else {
            return self.ordinary.classify_import(
                specifier,
                importing_file,
                workspace,
                visible_files,
                kind,
            );
        };
        let first = self.ordinary.classify_import(
            specifier,
            importing_file,
            workspace,
            skipped.ordinary_visible,
            kind,
        );
        if first.preferred_path().is_some() {
            return first;
        }
        let Some((resolver, reachable)) =
            skipped.second_for(specifier, importing_file, &self.ordinary, Some(workspace))
        else {
            return first;
        };
        let second =
            resolver.classify_import(specifier, importing_file, workspace, reachable, kind);
        if second.preferred_path().is_some() {
            second
        } else {
            first
        }
    }

    fn workspace_target(
        &self,
        workspace: &crate::codebase::workspace_resolution::IndexedWorkspaceMap,
        specifier: &str,
        importer: &Path,
        visible: &dyn crate::codebase::ts_resolver::VisiblePathLookup,
        load: WorkspaceLoadKind,
    ) -> Option<PathBuf> {
        let Some(skipped) = &self.skipped else {
            return self
                .ordinary
                .workspace_target(workspace, specifier, importer, visible, load);
        };
        self.ordinary
            .workspace_target(
                workspace,
                specifier,
                importer,
                skipped.ordinary_visible,
                load,
            )
            .or_else(|| {
                if !specifier.starts_with('#')
                    && !workspace.recognizes_specifier_from(specifier, importer)
                {
                    return None;
                }
                let (resolver, reachable) = skipped.resolver();
                resolver.workspace_target(workspace, specifier, importer, reachable, load)
            })
    }

    fn custom_conditions(&self, importer: &Path) -> &[String] {
        self.ordinary.custom_conditions(importer)
    }

    fn verbatim_module_syntax(&self, importing_file: &Path) -> bool {
        self.ordinary.verbatim_module_syntax(importing_file)
    }

    fn compiler_module(&self, importing_file: &Path) -> Option<&str> {
        self.ordinary.compiler_module(importing_file)
    }

    fn resolution_candidates(&self, specifier: &str, importing_file: &Path) -> BTreeSet<PathBuf> {
        self.ordinary
            .resolution_candidates(specifier, importing_file)
    }

    fn visible_files(&self) -> Option<&dyn crate::codebase::ts_resolver::VisiblePathLookup> {
        self.ordinary.visible_files()
    }

    fn matches_paths_alias(&self, specifier: &str, importing_file: &Path) -> bool {
        self.ordinary.matches_paths_alias(specifier, importing_file)
    }

    fn mapped_paths(&self, specifier: &str, importing_file: &Path) -> Vec<PathBuf> {
        self.ordinary.mapped_paths(specifier, importing_file)
    }

    fn mapped_prefix_paths(&self, prefix: &str, importing_file: &Path) -> Vec<PathBuf> {
        self.ordinary.mapped_prefix_paths(prefix, importing_file)
    }
}
