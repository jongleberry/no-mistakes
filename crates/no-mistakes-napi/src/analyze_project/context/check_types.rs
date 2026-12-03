struct SharedCheckPreparationOptions<'a> {
    config_path: Option<&'a Path>,
    tsconfig_path: Option<&'a Path>,
    deadlines: bool,
    effort: Option<no_mistakes::config::v2::Effort>,
    selection: no_mistakes::codebase::rules::rule_selectors::RuleSelection,
}

fn requested_check_preparation<'a>(
    options: &'a AnalyzeProjectOptions,
    config_path: Option<&'a Path>,
) -> Result<SharedCheckPreparationOptions<'a>> {
    let selection = options
        .reports
        .iter()
        .find(|request| request.report_type == "check")
        .map(|request| -> Result<_> {
            let parsed: ProjectOptions = serde_json::from_str(&project_options(request, options)?)?;
            no_mistakes::codebase::rules::rule_selectors::RuleSelection::parse(
                &parsed.only,
                &parsed.skip,
            )
        })
        .transpose()?
        .unwrap_or_default();
    Ok(SharedCheckPreparationOptions {
        config_path,
        tsconfig_path: options.tsconfig.as_deref().map(Path::new),
        deadlines: requested_deadline_evidence(options)?,
        effort: requested_check_effort(options)?,
        selection,
    })
}

struct SharedCheckContext {
    session: std::sync::Arc<no_mistakes::codebase::analysis_session::AnalysisSession>,
    root: PathBuf,
    config_path: Option<PathBuf>,
    tsconfig_path: Option<PathBuf>,
    prepared: no_mistakes::check_runner::prepared::PreparedCheckInputs,
    plan: no_mistakes::codebase::check_facts::CheckFactPlan,
    playwright_fact_plan: Option<no_mistakes::codebase::check_facts::PlaywrightFactPlan>,
    fact_files: Vec<PathBuf>,
    supplemental_call_site_files: Vec<PathBuf>,
    graph_files: Vec<PathBuf>,
    fs_files: Vec<PathBuf>,
    disable_directives: no_mistakes::codebase::rules::disable_directive_audit::PreparedDisableDirectives,
    prepared_graph: Option<no_mistakes::codebase::dependencies::graph::PreparedGraphConfig>,
    react_enabled: bool,
    queues_enabled: bool,
    unique_exports_enabled: bool,
    filesystem_rules_enabled: bool,
    graph_rules_enabled: bool,
    playwright_rules_enabled: bool,
    graph_plan: Option<no_mistakes::codebase::dependencies::graph::GraphBuildPlan>,
}

fn prepare_selected_config(
    session: &no_mistakes::codebase::analysis_session::AnalysisSession,
    root: &Path,
    config: &no_mistakes::config::v2::NoMistakesConfig,
    config_path: Option<&Path>,
    effort: Option<no_mistakes::config::v2::Effort>,
    selection: &no_mistakes::codebase::rules::rule_selectors::RuleSelection,
) -> Result<no_mistakes::config::v2::NoMistakesConfig> {
    let mut config = config.clone();
    config.effort_override = effort;
    selection.apply_to_config(&mut config);
    no_mistakes::codebase::rules::validate_rule_options_for_session(
        session, root, config_path, &config,
    )?;
    Ok(config)
}
