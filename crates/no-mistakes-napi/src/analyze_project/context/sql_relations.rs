fn prepared_sql_relations(
    request: &AnalyzeReportRequest,
    options: &AnalyzeProjectOptions,
) -> Result<no_mistakes::codebase::queries::sql_relations::PreparedSqlRelations> {
    let raw = super::options::command_options(request, options)?;
    let parsed: crate::queries::SqlRelationsOptions = serde_json::from_value(raw)?;
    let args = crate::queries::build_sql_relations_args(parsed);
    let cwd = std::env::current_dir().context("reading current directory")?;
    no_mistakes::codebase::queries::sql_relations::PreparedSqlRelations::new(&args, &cwd)
}

impl PreparedScope {
    fn sql_relations_report(&self, request: &AnalyzeReportRequest) -> Result<Box<RawValue>> {
        let prepared = prepared_sql_relations(request, &self.options)?;
        let report = no_mistakes::codebase::queries::sql_relations::json_with_session(
            &prepared,
            &self.traversal.session_arc(),
        )?;
        json_raw_text(report)
    }
}
