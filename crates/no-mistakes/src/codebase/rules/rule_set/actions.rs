//! GitHub Actions, shell and Dockerfile rules, one required field per rule.

use super::super::github_actions_host::NoMistakesActionsHost;
use super::super::validate_options::ValidationContext;
use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::ci_workflows::PreparedWorkflowTopologyInputs;
use crate::codebase::ts_source::SourceStore;
use crate::config::v2::{schema::RuleDef, NoMistakesConfig};
use anyhow::Result;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

pub type Diagnostics =
    fn(&NoMistakesActionsHost<'_>, &[PathBuf], bool) -> Result<AnalysisDiagnostics>;
pub type Validate = fn(&RuleDef, &ValidationContext<'_>) -> Result<()>;
pub type PreparedDiagnostics = fn(
    &NoMistakesActionsHost<'_>,
    &[PathBuf],
    Option<&AnalysisSession>,
    bool,
) -> Result<AnalysisDiagnostics>;

/// A rule whose first option error is its only one.
pub struct ActionsRule {
    pub validate: Validate,
    pub diagnostics: Diagnostics,
}

/// A rule without options.
pub struct OptionlessRule {
    pub diagnostics: Diagnostics,
}

/// A rule that lists every option error of an application.
pub struct ListedErrorsRule {
    pub collect_application_errors:
        fn(&NoMistakesActionsHost<'_>, &RuleDef) -> Result<BTreeSet<String>>,
    pub diagnostics: Diagnostics,
}

pub type RunnerCoverage =
    fn(&NoMistakesActionsHost<'_>, &[PathBuf], bool) -> Result<(AnalysisDiagnostics, bool)>;

pub struct RunnerPolicyRule {
    pub validate: Validate,
    pub diagnostics: Diagnostics,
    pub diagnostics_with_coverage: RunnerCoverage,
    pub compile_exclude_paths: fn(&RuleDef) -> Result<globset::GlobSet>,
    pub workflow_selected: fn(&NoMistakesActionsHost<'_>, &Path, &globset::GlobSet) -> bool,
    pub workflows_needing_runner_document:
        fn(&NoMistakesActionsHost<'_>, &[PathBuf]) -> Result<BTreeSet<PathBuf>>,
    pub guard_selected_workflows: fn(&NoMistakesActionsHost<'_>, &[PathBuf]),
    pub selector_paths: fn(&NoMistakesActionsHost<'_>, &RuleDef) -> Result<Vec<PathBuf>>,
}

pub struct WorkflowTopologyRequest<'a> {
    pub root: &'a Path,
    pub config: &'a NoMistakesConfig,
    pub session: Option<&'a AnalysisSession>,
    pub sources: &'a SourceStore,
    pub inputs: &'a PreparedWorkflowTopologyInputs,
    pub config_path: Option<&'a Path>,
    pub defer_suppression: bool,
}

pub struct WorkflowTopologyRule {
    pub validate: Validate,
    pub diagnostics: fn(WorkflowTopologyRequest<'_>) -> Result<AnalysisDiagnostics>,
}

pub struct ActionsRules {
    pub action_timeout_pair: ActionsRule,
    pub bash_empty_array_nounset: ActionsRule,
    pub cache_setup_policy: ActionsRule,
    pub checkout_credentials: ActionsRule,
    pub composite_step_schema: ActionsRule,
    pub consistent_action_pins: ActionsRule,
    pub container_image_policy: ActionsRule,
    pub docker_build_secrets: ActionsRule,
    pub docker_host_ports: ActionsRule,
    pub download_integrity: ActionsRule,
    pub env_policy: ActionsRule,
    pub gh_api_argument_safety: ActionsRule,
    pub job_permissions: ActionsRule,
    pub job_timeouts: ActionsRule,
    pub local_action_checkout: ActionsRule,
    pub max_inline_script_lines: ActionsRule,
    pub no_poll_wait_job: ActionsRule,
    pub pinned_hash: ActionsRule,
    pub pr_diff_range: ActionsRule,
    pub reusable_workflow_permissions: ActionsRule,
    pub run_command_policy: ActionsRule,
    pub script_expressions: ActionsRule,
    pub secret_allowlist: ActionsRule,
    pub step_timeouts: ActionsRule,
    pub test_timeout_literals: ActionsRule,
    pub vitest_project_selection: ActionsRule,
    pub workflow_script_paths: ActionsRule,
    pub zsh_readonly_parameter: ActionsRule,
    pub action_input_policy: ListedErrorsRule,
    pub cache_key_policy: ListedErrorsRule,
    pub no_required_pr_path_filters: ListedErrorsRule,
    pub no_insta_snapshot_updates: OptionlessRule,
    pub runner_policy: RunnerPolicyRule,
    pub workflow_topology_policy: WorkflowTopologyRule,
    pub cache_key_policy_prepared: PreparedDiagnostics,
    pub container_image_policy_prepared: PreparedDiagnostics,
    pub job_timeouts_partner_scope: fn(&RuleDef, &RuleDef) -> bool,
}
