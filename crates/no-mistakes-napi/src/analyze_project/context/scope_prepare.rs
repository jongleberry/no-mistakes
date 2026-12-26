fn scope_needs_config(options: &AnalyzeProjectOptions) -> bool {
    options.config.is_some()
        || options
            .reports
            .iter()
            .any(|request| match request.report_type.as_str() {
                "symbols" => {
                    request.options.get("mode").and_then(Value::as_str) == Some("signature-impact")
                        || request_has_language_file(request, options)
                }
                "importUsages" => false,
                kind if super::is_command_report(kind) => {
                    super::options::command_needs_config(request)
                }
                _ => true,
            })
}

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
