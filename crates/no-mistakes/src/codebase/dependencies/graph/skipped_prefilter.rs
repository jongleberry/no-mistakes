/// Fast negative filter deciding whether an unresolved specifier can possibly
/// resolve to a file in one of the repository's admittable skipped folders.
/// A wrong `true` costs one resolution; a wrong `false` loses an edge.
pub(crate) struct SkippedPreFilter<'a> {
    pub(crate) root: &'a Path,
    pub(crate) dir_mask: u8,
    paths_target_in_skipped: bool,
    base_url_in_skipped: bool,
}

impl<'a> SkippedPreFilter<'a> {
    pub(crate) fn new(
        root: &'a Path,
        dir_mask: u8,
        tsconfig: &TsConfig,
        catalog: Option<&crate::codebase::ts_resolver::TsConfigCatalog>,
    ) -> Self {
        let paths_target_in_skipped =
            tsconfig_paths_may_target_skipped(root, dir_mask, tsconfig)
                || catalog.is_some_and(|catalog| {
                    catalog.any_config(|cfg| tsconfig_paths_may_target_skipped(root, dir_mask, cfg))
                });
        let base_url_in_skipped = dir_mask != 0
            && (tsconfig
                .base_url
                .as_deref()
                .is_some_and(|dir| path_has_admittable_dir(root, dir, dir_mask))
                || catalog.is_some_and(|catalog| {
                    catalog.any_base_url(|dir| path_has_admittable_dir(root, dir, dir_mask))
                }));
        Self {
            root,
            dir_mask,
            paths_target_in_skipped,
            base_url_in_skipped,
        }
    }

    /// Cheap import-text check needing no `ProjectImportResolver`.
    pub(crate) fn specifier_may_target_skipped(
        &self,
        specifier: &str,
        importing_file: &Path,
        in_skipped_dir: bool,
        workspace: Option<&crate::codebase::workspace_resolution::IndexedWorkspaceMap>,
    ) -> bool {
        if self.dir_mask == 0 {
            return false;
        }
        if specifier.starts_with('#') {
            return true;
        }
        if specifier.starts_with('.') || Path::new(specifier).is_absolute() {
            return in_skipped_dir || specifier_has_admittable_dir(specifier, self.dir_mask);
        }
        if specifier_has_admittable_dir(specifier, self.dir_mask) || self.base_url_in_skipped {
            return true;
        }
        if workspace.is_some_and(|workspace| {
            workspace.has_resolvable_packages()
                && workspace.recognizes_specifier_from(specifier, importing_file)
        }) {
            return true;
        }
        self.paths_target_in_skipped
    }

    pub(crate) fn may_target_skipped(
        &self,
        specifier: &str,
        importing_file: &Path,
        in_skipped_dir: bool,
        ordinary: &crate::codebase::ts_resolver::ProjectImportResolver<'_>,
        workspace: Option<&crate::codebase::workspace_resolution::IndexedWorkspaceMap>,
    ) -> bool {
        if !self.specifier_may_target_skipped(specifier, importing_file, in_skipped_dir, workspace)
        {
            return false;
        }
        if !self.paths_target_in_skipped
            || specifier.starts_with('#')
            || specifier.starts_with('.')
            || Path::new(specifier).is_absolute()
            || specifier_has_admittable_dir(specifier, self.dir_mask)
            || self.base_url_in_skipped
            || workspace.is_some_and(|workspace| {
                workspace.has_resolvable_packages()
                    && workspace.recognizes_specifier_from(specifier, importing_file)
            })
        {
            return true;
        }
        ordinary.matches_paths_alias(specifier, importing_file)
    }
}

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
        let prefilter = SkippedPreFilter::new(
            graph_files.skipped_root(),
            graph_files.candidate_dir_mask(),
            tsconfig,
            catalog,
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
        &'a GraphFiles,
    ) {
        let tiers = self.graph_files.get_or_init_tiers(self.session);
        let resolver = self.resolver.get_or_init(|| {
            crate::codebase::ts_resolver::ProjectImportResolver::new(
                self.tsconfig,
                self.catalog,
                &tiers.reachable,
                Some(&tiers.cache),
                self.session,
            )
        });
        (resolver, &tiers.reachable)
    }

    fn second_for(
        &self,
        specifier: &str,
        importing_file: &Path,
        ordinary: &crate::codebase::ts_resolver::ProjectImportResolver<'_>,
        workspace: Option<&crate::codebase::workspace_resolution::IndexedWorkspaceMap>,
    ) -> Option<(
        &crate::codebase::ts_resolver::ProjectImportResolver<'a>,
        &'a GraphFiles,
    )> {
        let in_skipped_dir =
            path_has_admittable_dir(self.prefilter.root, importing_file, self.prefilter.dir_mask);
        self.prefilter
            .may_target_skipped(
                specifier,
                importing_file,
                in_skipped_dir,
                ordinary,
                workspace,
            )
            .then(|| self.resolver())
    }
}
