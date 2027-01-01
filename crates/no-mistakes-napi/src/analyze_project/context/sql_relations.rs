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

/// The files the batch's `sqlRelations` reports name, for the fact pass.
fn sql_relation_targets(
    traversal: Option<&SharedTraversalContext>,
    options: &AnalyzeProjectOptions,
) -> Result<(
    no_mistakes::codebase::ts_source::facts::SqlRelationTargets,
    Vec<PathBuf>,
)> {
    let mut targets = Default::default();
    let mut files = Vec::new();
    for request in &options.reports {
        if request.report_type == "sqlRelations" {
            let mut prepared = prepared_sql_relations(request, options)?;
            if let Some(traversal) = traversal {
                prepared.configure_identifiers(
                    &traversal.session_arc(),
                    options.config.as_deref().map(Path::new),
                )?;
            }
            files.extend(prepared.add_targets(&mut targets));
        }
    }
    Ok((targets, files))
}

impl PreparedScope {
    fn sql_relations_report(&self, request: &AnalyzeReportRequest) -> Result<Box<RawValue>> {
        let mut prepared = prepared_sql_relations(request, &self.options)?;
        prepared.configure_identifiers(
            &self.traversal.session_arc(),
            self.options.config.as_deref().map(Path::new),
        )?;
        let report = no_mistakes::codebase::queries::sql_relations::json_with_facts(
            &prepared,
            &self.traversal.session_arc(),
            self.traversal.prepared_facts(),
        )?;
        json_raw_text(report)
    }
}
