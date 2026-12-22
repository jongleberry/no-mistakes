use anyhow::Result;
use no_mistakes::codebase::rules::{self, analysis_policy::AnalysisDiagnostics};
use no_mistakes::codebase::ts_source::SourceStore;
use no_mistakes::config::v2::NoMistakesConfig;
use std::path::{Path, PathBuf};

pub(super) type WorkflowCheck =
    fn(&Path, &NoMistakesConfig, &[PathBuf], &SourceStore, bool) -> Result<AnalysisDiagnostics>;

pub(super) const CHECKS: &[(&str, WorkflowCheck)] = &[
    (
        rules::container_image_policy::RULE_ID,
        rules::container_image_policy::diagnostics_with_files_and_sources,
    ),
    (
        rules::docker_build_secrets::RULE_ID,
        rules::docker_build_secrets::diagnostics_with_files_and_sources,
    ),
    (
        rules::github_actions_reusable_workflow_permissions::RULE_ID,
        rules::github_actions_reusable_workflow_permissions::diagnostics_with_files_and_sources,
    ),
    (
        rules::github_actions_runner_policy::RULE_ID,
        rules::github_actions_runner_policy::diagnostics_with_files_and_sources,
    ),
    (
        rules::github_actions_cache_setup_policy::RULE_ID,
        rules::github_actions_cache_setup_policy::diagnostics_with_files_and_sources,
    ),
    (
        rules::github_actions_cache_key_policy::RULE_ID,
        rules::github_actions_cache_key_policy::diagnostics_with_files_and_sources,
    ),
    (
        rules::github_actions_action_timeout_pair::RULE_ID,
        rules::github_actions_action_timeout_pair::diagnostics_with_files_and_sources,
    ),
    (
        rules::github_actions_docker_host_ports::RULE_ID,
        rules::github_actions_docker_host_ports::diagnostics_with_files_and_sources,
    ),
    (
        rules::github_actions_no_poll_wait_job::RULE_ID,
        rules::github_actions_no_poll_wait_job::diagnostics_with_files_and_sources,
    ),
    (
        rules::github_actions_vitest_project_selection::RULE_ID,
        rules::github_actions_vitest_project_selection::diagnostics_with_files_and_sources,
    ),
    (
        rules::github_actions_local_action_checkout::RULE_ID,
        rules::github_actions_local_action_checkout::diagnostics_with_files_and_sources,
    ),
    (
        rules::github_actions_no_required_pr_path_filters::RULE_ID,
        rules::github_actions_no_required_pr_path_filters::diagnostics_with_files_and_sources,
    ),
    (
        rules::github_actions_checkout_credentials::RULE_ID,
        rules::github_actions_checkout_credentials::diagnostics_with_files_and_sources,
    ),
    (
        rules::github_actions_job_permissions::RULE_ID,
        rules::github_actions_job_permissions::diagnostics_with_files_and_sources,
    ),
    (
        rules::github_actions_secret_allowlist::RULE_ID,
        rules::github_actions_secret_allowlist::diagnostics_with_files_and_sources,
    ),
    (
        rules::github_actions_consistent_action_pins::RULE_ID,
        rules::github_actions_consistent_action_pins::diagnostics_with_files_and_sources,
    ),
    (
        rules::github_actions_env_policy::RULE_ID,
        rules::github_actions_env_policy::diagnostics_with_files_and_sources,
    ),
    (
        rules::github_actions_no_insta_snapshot_updates::RULE_ID,
        rules::github_actions_no_insta_snapshot_updates::diagnostics_with_files_and_sources,
    ),
    (
        rules::github_actions_run_command_policy::RULE_ID,
        rules::github_actions_run_command_policy::diagnostics_with_files_and_sources,
    ),
    (
        rules::github_actions_workflow_script_paths::RULE_ID,
        rules::github_actions_workflow_script_paths::diagnostics_with_files_and_sources,
    ),
    (
        rules::github_actions_step_timeouts::RULE_ID,
        rules::github_actions_step_timeouts::diagnostics_with_files_and_sources,
    ),
    (
        rules::github_actions_job_timeouts::RULE_ID,
        job_timeouts_diagnostics,
    ),
    (
        rules::github_actions_pr_diff_range::RULE_ID,
        rules::github_actions_pr_diff_range::diagnostics_with_files_and_sources,
    ),
];

fn job_timeouts_diagnostics(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    sources: &SourceStore,
    defer_suppression: bool,
) -> Result<AnalysisDiagnostics> {
    Ok(AnalysisDiagnostics {
        findings: rules::github_actions_job_timeouts::check_with_files_and_sources_deferred(
            root,
            config,
            files,
            sources,
            defer_suppression,
        )?,
        ..AnalysisDiagnostics::default()
    })
}

#[cfg(test)]
#[path = "checks_tests.rs"]
mod tests;
