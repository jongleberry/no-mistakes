use crate::codebase::{rules, rules::RuleFinding, ts_source::SourceStore};
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use std::path::{Path, PathBuf};

pub fn first_rule_line(root: &Path, cfg: &NoMistakesConfig, sources: &SourceStore) -> usize {
    rules::config_diagnostic::ConfigAnchor::resolve(root, cfg, Some(sources), &cfg.rules[0])
        .rule_line()
}

pub fn prefix_globs(root: &Path, base: &Path, patterns: &[String]) -> Vec<String> {
    crate::integration_tests::project_config::prefix_globs(root, base, patterns)
}

pub fn suppress(root: &Path, findings: &mut Vec<RuleFinding>, sources: &SourceStore) {
    rules::suppress_rule_findings_with_sources(root, findings, sources);
}

pub fn checkout(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    sources: &SourceStore,
) -> Result<Vec<RuleFinding>> {
    rules::github_actions_checkout_credentials::check_with_files_and_sources(
        root, config, files, sources,
    )
}

pub fn permissions(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    sources: &SourceStore,
) -> Result<Vec<RuleFinding>> {
    rules::github_actions_job_permissions::check_with_files_and_sources(
        root, config, files, sources,
    )
}

pub fn docker(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    sources: &SourceStore,
) -> Result<Vec<RuleFinding>> {
    rules::docker_build_secrets::check_with_files_and_sources(root, config, files, sources)
}

pub fn add_location(
    config: &mut NoMistakesConfig,
    global: no_mistakes_rule_kernel::validate_options::ConfigPath,
    path: PathBuf,
    local: no_mistakes_rule_kernel::validate_options::ConfigPath,
) {
    config.config_provenance.insert(global, path, local);
}

pub fn effective_path(
    root: &Path,
    config: Option<&Path>,
    files: &[PathBuf],
) -> Result<Option<PathBuf>> {
    crate::config::v2::effective_v2_config_path_from_visible(root, config, files)
}

pub fn workflows(
    root: &Path,
    ci: &crate::config::v2::schema::CiConfig,
) -> crate::codebase::ci_workflows::ParsedWorkflowSet {
    crate::codebase::ci_workflows::load_workflow_documents(root, ci)
}

pub fn rust_diagnostics(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    sources: &SourceStore,
    defer: bool,
    parse: impl Fn(&str) -> syn::Result<syn::File> + Sync,
) -> Result<no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics> {
    rules::rust_rules_combined::diagnostics_with_parser(root, config, files, sources, defer, parse)
}

pub fn route_diagnostics(
    root: &Path,
    config: &NoMistakesConfig,
    facts: &crate::codebase::check_facts::CheckFactMap,
    sources: &SourceStore,
    defer: bool,
) -> Result<no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics> {
    rules::server_route_client_boundary::diagnostics_with_facts_for_aggregate_and_session(
        root, config, facts, sources, None, defer, None,
    )
}

pub fn run_all_with_session(
    session: &std::sync::Arc<crate::codebase::analysis_session::AnalysisSession>,
    root: PathBuf,
) -> Result<crate::check_runner::CheckResults> {
    run_all_with_session_config(session, root, None)
}

pub fn run_all_with_session_config(
    session: &std::sync::Arc<crate::codebase::analysis_session::AnalysisSession>,
    root: PathBuf,
    config_path: Option<PathBuf>,
) -> Result<crate::check_runner::CheckResults> {
    crate::check_runner::run_all::run_all_with_session_options(
        session,
        root,
        config_path,
        None,
        false,
        false,
        crate::check_runner::AnalysisOptions::default(),
    )
}

pub fn prepare_default_with_session(
    session: &crate::codebase::analysis_session::AnalysisSession,
    root: &Path,
) -> Result<crate::check_runner::prepared::PreparedCheckInputs> {
    crate::check_runner::prepared::prepare_with_session(
        session,
        root,
        None,
        None,
        None,
        &crate::codebase::rules::rule_selectors::RuleSelection::default(),
        crate::check_runner::prepared::PrepareFlags {
            deadlines: false,
            allow_shrink_base: None,
        },
    )
}

pub fn correspondence_baseline_findings(
    root: &Path,
    config: &NoMistakesConfig,
    files: Vec<PathBuf>,
    sources: &SourceStore,
    skip_application: bool,
) -> Result<Vec<RuleFinding>> {
    use crate::codebase::check_outcome::{check_application_key, CheckFailure, Prerequisite};
    use crate::codebase::dependencies::graph::DepGraph;
    use crate::codebase::rules::{graph_rule_findings_with_session, host::GraphRuleRequest};

    let plan = rules::test_correspondence::graph_plan(config)
        .expect("config must enable test-correspondence");
    let tsconfig = crate::codebase::ts_resolver::TsConfig {
        dir: root.to_path_buf(),
        paths_dir: root.to_path_buf(),
        ..Default::default()
    };
    let graph = DepGraph::build_with_plan(root, &tsconfig, plan)?;
    let shared = crate::codebase::check_facts::CheckFactMap {
        files,
        ..Default::default()
    };
    let session = crate::codebase::analysis_session::AnalysisSession::disabled();
    session.enable_partial_checks();
    session.set_check_prerequisite("codebase.canonical-graph", Prerequisite::Ready(()));
    if skip_application {
        session.set_check_prerequisite(
            &check_application_key(&config.rules[0], 1),
            Prerequisite::Failed(vec![CheckFailure {
                consumer: rules::test_correspondence::RULE_ID.into(),
                file: None,
                property: None,
                message: "failed application".into(),
            }]),
        );
    }
    let mut request = GraphRuleRequest::for_test(root, config, &shared, None);
    request.dependency_graph = Some(&graph);
    request.sources = Some(sources);
    let output = graph_rule_findings_with_session(request, Some(&session))?;
    Ok(output.findings)
}

pub fn graph_rule_findings_for_test(
    request: crate::codebase::rules::host::GraphRuleRequest<'_>,
    session: Option<&crate::codebase::analysis_session::AnalysisSession>,
) -> Result<no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics> {
    rules::graph_rule_findings_with_session(request, session)
}
