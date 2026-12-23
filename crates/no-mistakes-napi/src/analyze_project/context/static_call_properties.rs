fn prepared_static_call_properties(
    request: &AnalyzeReportRequest,
    options: &AnalyzeProjectOptions,
) -> Result<no_mistakes::codebase::queries::static_call_properties::PreparedStaticCallProperties> {
    let raw = super::options::command_options(request, options)?;
    let parsed: crate::queries::StaticCallPropertiesOptions = serde_json::from_value(raw)?;
    let args = crate::queries::build_static_call_properties_args(parsed)?;
    let cwd = std::env::current_dir().context("reading current directory")?;
    no_mistakes::codebase::queries::static_call_properties::PreparedStaticCallProperties::new(
        &args, &cwd,
    )
}

/// The named files join the fact pass even when discovery would not reach them.
fn static_call_property_files(options: &AnalyzeProjectOptions) -> Result<Vec<PathBuf>> {
    let mut files = Vec::new();
    for request in &options.reports {
        if request.report_type == "staticCallProperties" {
            files.extend_from_slice(prepared_static_call_properties(request, options)?.files());
        }
    }
    Ok(files)
}

impl PreparedScope {
    fn static_call_properties_report(
        &self,
        request: &AnalyzeReportRequest,
    ) -> Result<Box<RawValue>> {
        let prepared = prepared_static_call_properties(request, &self.options)?;
        let report = no_mistakes::codebase::queries::static_call_properties::json_with_facts(
            &prepared,
            self.traversal.prepared_facts(),
        )?;
        json_raw_text(report)
    }
}
