/// The resolver of graph construction. Over a universe with skipped files it
/// resolves in two steps (see [`SkippedTiers`]); otherwise it is the ordinary
/// project resolver.
pub(crate) struct GraphImportResolver<'a> {
    ordinary: crate::codebase::ts_resolver::ProjectImportResolver<'a>,
    skipped: Option<SkippedResolver<'a>>,
}

struct SkippedResolver<'a> {
    resolver: crate::codebase::ts_resolver::ProjectImportResolver<'a>,
    ordinary_visible: &'a dyn crate::codebase::ts_resolver::VisiblePathLookup,
    reachable: &'a GraphFiles,
    tsconfig: &'a TsConfig,
    catalog: Option<&'a crate::codebase::ts_resolver::TsConfigCatalog>,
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
        let tiers = graph_files.active_tiers();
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
        let skipped = tiers.map(|tiers| SkippedResolver {
            resolver: crate::codebase::ts_resolver::ProjectImportResolver::new(
                tsconfig,
                catalog,
                &tiers.reachable,
                Some(&tiers.cache),
                session,
            ),
            ordinary_visible,
            reachable: &tiers.reachable,
            tsconfig,
            catalog,
        });
        Self { ordinary, skipped }
    }
}

impl ImportResolution for GraphImportResolver<'_> {
    fn resolve(&self, specifier: &str, importing_file: &Path) -> Option<PathBuf> {
        self.ordinary.resolve(specifier, importing_file).or_else(|| {
            self.skipped
                .as_ref()
                .filter(|skipped| skipped.may_name_candidate(specifier, importing_file, None))
                .and_then(|skipped| skipped.resolver.resolve(specifier, importing_file))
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
        if first.preferred_path().is_some()
            || !skipped.may_name_candidate(specifier, importing_file, Some(workspace))
        {
            return first;
        }
        let second = skipped.resolver.classify_import(
            specifier,
            importing_file,
            workspace,
            skipped.reachable,
            kind,
        );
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
            .workspace_target(workspace, specifier, importer, skipped.ordinary_visible, load)
            .or_else(|| {
                if !skipped.may_name_candidate(specifier, importer, Some(workspace)) {
                    return None;
                }
                skipped.resolver.workspace_target(
                    workspace,
                    specifier,
                    importer,
                    skipped.reachable,
                    load,
                )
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
}
