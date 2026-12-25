impl PreparedScopePlan {
    fn prepare(
        options: &AnalyzeProjectOptions,
        demand_options: &AnalyzeProjectOptions,
        visible_paths: std::sync::Arc<no_mistakes::codebase::ts_source::VisiblePathSnapshot>,
        session: std::sync::Arc<no_mistakes::codebase::analysis_session::AnalysisSession>,
    ) -> Result<Self> {
        no_mistakes::ast::with_request_parse_cache(|| {
            Self::prepare_with_cache(options, demand_options, visible_paths, session)
        })
    }

}
