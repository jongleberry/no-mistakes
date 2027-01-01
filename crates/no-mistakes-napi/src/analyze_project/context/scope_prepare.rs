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
            let plan = Self::prepare_with_cache(options, demand_options, visible_paths, session)?;
            if needs_rust_origins(demand_options)? {
                plan.primary.sources.request_rust_origins();
            } else {
                plan.primary.sources.declare_no_rust_item_queries();
            }
            Ok(plan)
        })
    }
}

// An ordinary symbols or deadExports request can materialize the shared facts first.
fn needs_rust_origins(options: &AnalyzeProjectOptions) -> Result<bool> {
    let rust = |path: &Path| {
        no_mistakes::codebase::queries::lang_refs::language_label(path) == Some("rust")
    };
    for request in &options.reports {
        match request.report_type.as_str() {
            "callSites" => {
                let raw = super::options::command_options(request, options)?;
                let parsed: crate::queries::CallSitesOptions = serde_json::from_value(raw)?;
                if rust(Path::new(&parsed.file)) {
                    return Ok(true);
                }
            }
            "symbols" => {
                let raw = super::symbols_options(request, options)?;
                let args = crate::codebase::build_symbols_args(serde_json::from_str(&raw)?)?;
                if args.mode == no_mistakes::codebase::symbols::SymbolsMode::SignatureImpact
                    && args.files.iter().any(|p| rust(p))
                {
                    return Ok(true);
                }
            }
            _ => {}
        }
    }
    Ok(false)
}
