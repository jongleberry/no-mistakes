struct SharedCheckPreparationOptions<'a> {
    test_body_selection: Option<std::sync::Arc<no_mistakes::codebase::rules::test_no_duplicate_bodies::TestBodySelection>>,
    config_path: Option<&'a Path>,
    tsconfig_path: Option<&'a Path>,
    deadlines: bool,
    live_catalog: bool,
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
        test_body_selection: None,
        config_path,
        tsconfig_path: options.tsconfig.as_deref().map(Path::new),
        deadlines: requested_deadline_evidence(options)?,
        live_catalog: options.reports.iter().any(|request| {
            request.report_type == "check"
                && request
                    .options
                    .get("connectionEnv")
                    .is_some_and(serde_json::Value::is_string)
        }),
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
    disable_directives:
        no_mistakes::codebase::rules::disable_directive_audit::PreparedDisableDirectives,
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
    mut config: std::sync::Arc<no_mistakes::config::v2::NoMistakesConfig>,
    check: &SharedCheckPreparationOptions<'_>,
) -> Result<std::sync::Arc<no_mistakes::config::v2::NoMistakesConfig>> {
    if !check.selection.is_empty() || check.effort.is_some() {
        let selected = std::sync::Arc::make_mut(&mut config);
        selected.effort_override = check.effort;
        check.selection.apply_to_config(
            root,
            selected,
            &session.visible_paths(root).paths_for(root),
        );
    }
    no_mistakes::codebase::rules::validate_rule_options_for_session(
        session,
        root,
        check.config_path,
        &config,
    )?;
    Ok(config)
}

fn prepare_test_body_selection(
    include_check: bool,
    root: &Path,
    config: &no_mistakes::config::v2::NoMistakesConfig,
    visible: &no_mistakes::codebase::ts_source::VisiblePathSnapshot,
    session: &no_mistakes::codebase::analysis_session::AnalysisSession,
) -> Result<std::sync::Arc<no_mistakes::codebase::rules::test_no_duplicate_bodies::TestBodySelection>> {
    if !include_check {
        return Ok(Default::default());
    }
    no_mistakes::check_runner::prepared::prepare_test_body_selection(root, config, visible, session)
}
