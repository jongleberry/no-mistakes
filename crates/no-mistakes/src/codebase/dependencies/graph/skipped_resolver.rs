/// Two-step resolver for graph construction over skipped files (see [`SkippedTiers`]).
/// After [`SkippedPreFilter`] passes, build the skipped tier lazily if
/// `ordinary` missed the compiler target or a value load lacks a runtime entry.
pub(crate) struct GraphImportResolver<'a> {
    ordinary: ProjectImportResolver<'a>,
    skipped: Option<SkippedResolver<'a>>,
}

impl<'a> GraphImportResolver<'a> {
    /// `overlay` replaces the visible files of the first step.
    pub(crate) fn new(
        tsconfig: &'a TsConfig,
        catalog: Option<&'a TsConfigCatalog>,
        graph_files: &'a GraphFiles,
        overlay: Option<&'a dyn VisiblePathLookup>,
        cache: Option<&'a ImportResolutionCache>,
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

    /// Enables two-step resolution even before skipped candidates are probed.
    pub(crate) fn new_lazy(
        tsconfig: &'a TsConfig,
        catalog: Option<&'a TsConfigCatalog>,
        graph_files: &'a GraphFiles,
        overlay: Option<&'a dyn VisiblePathLookup>,
        cache: Option<&'a ImportResolutionCache>,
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
        catalog: Option<&'a TsConfigCatalog>,
        graph_files: &'a GraphFiles,
        overlay: Option<&'a dyn VisiblePathLookup>,
        cache: Option<&'a ImportResolutionCache>,
        session: &'a crate::codebase::analysis_session::AnalysisSession,
        allow_unprobed_candidates: bool,
    ) -> Self {
        let enable_skipped = graph_files.active_tiers().is_some()
            || (allow_unprobed_candidates && graph_files.has_skipped_candidates());
        let ordinary_visible: &'a dyn VisiblePathLookup = overlay.unwrap_or(graph_files.ordinary());
        let ordinary =
            graph_files.import_resolver(tsconfig, catalog, ordinary_visible, cache, session);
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
        visible_files: &dyn VisiblePathLookup,
        kind: ImportKind,
    ) -> ImportClassification {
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
        if first.typescript_preferred_path().is_some()
            && !(first.typescript_workspace_checked() && kind != ImportKind::Type && first.workspace_path().is_none())
        {
            return first;
        }
        let Some((resolver, reachable)) =
            skipped.second_for(specifier, importing_file, &self.ordinary, Some(workspace))
        else {
            return first;
        };
        let second = resolver.classify_import(specifier, importing_file, workspace, reachable, kind);
        if second.preferred_path().is_some() { second } else { first }
    }

    fn workspace_target(
        &self,
        workspace: &crate::codebase::workspace_resolution::IndexedWorkspaceMap,
        specifier: &str,
        importer: &Path,
        visible: &dyn VisiblePathLookup,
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

    fn possible_custom_conditions(&self, importer: &Path) -> &[String] {
        self.ordinary.possible_custom_conditions(importer)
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

    fn emit_options_for_catalog(&self, catalog: &TsConfigCatalog, importing_file: &Path) -> Option<Option<&crate::codebase::ts_resolver::EmitOptions>> {
        self.ordinary.emit_options_for_catalog(catalog, importing_file)
    }

    fn resolution_candidates(&self, specifier: &str, importing_file: &Path) -> BTreeSet<PathBuf> {
        self.ordinary.resolution_candidates(specifier, importing_file)
    }

    fn visible_files(&self) -> Option<&dyn VisiblePathLookup> {
        self.ordinary.visible_files()
    }

    fn matches_paths_alias(&self, specifier: &str, importing_file: &Path) -> bool {
        self.ordinary.matches_paths_alias(specifier, importing_file)
    }

    fn matches_only_catchall_paths_alias(&self, specifier: &str, importing_file: &Path) -> bool {
        self.ordinary.matches_only_catchall_paths_alias(specifier, importing_file)
    }

    fn mapped_paths(&self, specifier: &str, importing_file: &Path) -> Vec<PathBuf> {
        self.ordinary.mapped_paths(specifier, importing_file)
    }

    fn mapped_prefix_paths(&self, prefix: &str, importing_file: &Path) -> Vec<MappedPrefixEntry> {
        self.ordinary.mapped_prefix_paths(prefix, importing_file)
    }
}
