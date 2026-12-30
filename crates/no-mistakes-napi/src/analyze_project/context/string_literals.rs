fn prepared_string_literals(
    request: &AnalyzeReportRequest,
    options: &AnalyzeProjectOptions,
) -> Result<(
    no_mistakes::codebase::queries::string_literals::PreparedStringLiterals,
    crate::options::JsonOutputFormat,
)> {
    let raw = super::options::command_options(request, options)?;
    let parsed: crate::queries::StringLiteralsOptions = serde_json::from_value(raw)?;
    let format = parsed.format;
    let args = crate::queries::build_string_literals_args(parsed);
    let cwd = std::env::current_dir().context("reading current directory")?;
    Ok((
        no_mistakes::codebase::queries::string_literals::PreparedStringLiterals::new(&args, &cwd)?,
        format,
    ))
}

/// The named files join the fact pass even when discovery would not reach them.
fn string_literal_files(options: &AnalyzeProjectOptions) -> Result<Vec<PathBuf>> {
    let mut files = Vec::new();
    for request in &options.reports {
        if request.report_type == "stringLiterals" {
            files.extend_from_slice(prepared_string_literals(request, options)?.0.files());
        }
    }
    Ok(files)
}

impl PreparedScope {
    fn string_literals_report(&self, request: &AnalyzeReportRequest) -> Result<Box<RawValue>> {
        let (prepared, format) = prepared_string_literals(request, &self.options)?;
        let report = match format {
            crate::options::JsonOutputFormat::Json => {
                no_mistakes::codebase::queries::string_literals::json_with_facts(
                    &prepared,
                    self.traversal.prepared_facts(),
                )?
            }
            crate::options::JsonOutputFormat::CompactJson => {
                no_mistakes::codebase::queries::string_literals::compact_json_with_facts(
                    &prepared,
                    self.traversal.prepared_facts(),
                )?
            }
        };
        json_raw_text(report)
    }
}
