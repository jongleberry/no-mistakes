struct SkippedResolver<'a> {
    tsconfig: &'a TsConfig,
    catalog: Option<&'a crate::codebase::ts_resolver::TsConfigCatalog>,
    graph_files: &'a GraphFiles,
    ordinary_visible: &'a dyn crate::codebase::ts_resolver::VisiblePathLookup,
    session: &'a crate::codebase::analysis_session::AnalysisSession,
    prefilter: SkippedPreFilter<'a>,
    resolver: std::sync::OnceLock<crate::codebase::ts_resolver::ProjectImportResolver<'a>>,
}

impl<'a> SkippedResolver<'a> {
    fn new(
        tsconfig: &'a TsConfig,
        catalog: Option<&'a crate::codebase::ts_resolver::TsConfigCatalog>,
        graph_files: &'a GraphFiles,
        ordinary_visible: &'a dyn crate::codebase::ts_resolver::VisiblePathLookup,
        session: &'a crate::codebase::analysis_session::AnalysisSession,
    ) -> Self {
        let prefilter = SkippedPreFilter::new_with_emitted(
            graph_files.skipped_root(),
            graph_files.candidate_dir_mask(),
            graph_files.emitted_outputs(),
            tsconfig,
            catalog,
            session,
        );
        Self {
            tsconfig,
            catalog,
            graph_files,
            ordinary_visible,
            session,
            prefilter,
            resolver: std::sync::OnceLock::new(),
        }
    }

    fn resolver(
        &self,
    ) -> (
        &crate::codebase::ts_resolver::ProjectImportResolver<'a>,
        &dyn crate::codebase::ts_resolver::VisiblePathLookup,
    ) {
        let tiers = self.graph_files.get_or_init_tiers(self.session);
        let reachable = tiers.reachable_visible(self.session);
        let resolver = self.resolver.get_or_init(|| {
            crate::codebase::ts_resolver::ProjectImportResolver::new_with_prepared_visible(
                self.tsconfig,
                self.catalog,
                std::sync::Arc::clone(reachable),
                Some(&tiers.cache),
                self.session,
            )
        });
        (resolver, reachable.as_ref())
    }

    fn second_for(
        &self,
        specifier: &str,
        importing_file: &Path,
        ordinary: &crate::codebase::ts_resolver::ProjectImportResolver<'_>,
        workspace: Option<&crate::codebase::workspace_resolution::IndexedWorkspaceMap>,
    ) -> Option<(
        &crate::codebase::ts_resolver::ProjectImportResolver<'a>,
        &dyn crate::codebase::ts_resolver::VisiblePathLookup,
    )> {
        let in_skipped_dir =
            path_has_admittable_dir(self.prefilter.root, importing_file, self.prefilter.dir_mask);
        self.prefilter
            .may_target_skipped(specifier, importing_file, in_skipped_dir, ordinary, workspace)
            .then(|| self.resolver())
    }
}
