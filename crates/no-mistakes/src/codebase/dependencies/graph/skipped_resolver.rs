/// Two-step resolver for graph construction over skipped files (see [`SkippedTiers`]).
/// After [`SkippedPreFilter`] passes, build the skipped tier lazily if
/// `ordinary` missed the compiler target or a value load lacks a runtime entry.
#[doc(hidden)]
pub struct GraphImportResolver<'a> {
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
    #[doc(hidden)]
    pub fn new_lazy(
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
        let ordinary = graph_files.import_resolver(tsconfig, catalog, overlay, cache, session);
        let skipped = enable_skipped.then(|| {
            SkippedResolver::new(tsconfig, catalog, graph_files, ordinary_visible, session)
        });
        Self { ordinary, skipped }
    }
}

include!("skipped_resolver_facade.rs");
