use crate::codebase::{rules, rules::RuleFinding, ts_source::SourceStore};
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use std::path::{Path, PathBuf};

pub fn first_rule_line(root: &Path, cfg: &NoMistakesConfig, sources: &SourceStore) -> usize {
    rules::config_diagnostic::ConfigAnchor::resolve(root, cfg, Some(sources), &cfg.rules[0])
        .rule_line()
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
