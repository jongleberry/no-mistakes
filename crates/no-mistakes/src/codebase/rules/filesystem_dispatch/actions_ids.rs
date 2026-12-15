use crate::codebase::rules::{
    github_actions_action_input_policy, github_actions_action_timeout_pair,
    github_actions_cache_key_policy, github_actions_cache_setup_policy,
    github_actions_checkout_credentials, github_actions_composite_step_schema,
    github_actions_docker_host_ports, github_actions_download_integrity,
    github_actions_job_permissions, github_actions_job_timeouts,
    github_actions_local_action_checkout, github_actions_max_inline_script_lines,
    github_actions_no_insta_snapshot_updates, github_actions_no_required_pr_path_filters,
    github_actions_pinned_hash, github_actions_reusable_workflow_permissions,
    github_actions_run_command_policy, github_actions_script_expressions,
    github_actions_step_timeouts, github_actions_test_timeout_literals,
    github_actions_vitest_project_selection, github_actions_workflow_files,
    github_actions_workflow_script_paths,
};

pub(super) const GITHUB_ACTIONS_ACTION_INPUT_POLICY: &str =
    github_actions_action_input_policy::RULE_ID;
pub(super) const GITHUB_ACTIONS_ENV_POLICY: &str =
    github_actions_workflow_files::env_policy::RULE_ID;
pub(super) const GITHUB_ACTIONS_ACTION_TIMEOUT_PAIR: &str =
    github_actions_action_timeout_pair::RULE_ID;
pub(super) const GITHUB_ACTIONS_CACHE_KEY_POLICY: &str = github_actions_cache_key_policy::RULE_ID;
pub(super) const GITHUB_ACTIONS_CACHE_SETUP_POLICY: &str =
    github_actions_cache_setup_policy::RULE_ID;
pub(super) const GITHUB_ACTIONS_COMPOSITE_STEP_SCHEMA: &str =
    github_actions_composite_step_schema::RULE_ID;
pub(super) const GITHUB_ACTIONS_JOB_TIMEOUTS: &str = github_actions_job_timeouts::RULE_ID;
pub(super) const GITHUB_ACTIONS_LOCAL_ACTION_CHECKOUT: &str =
    github_actions_local_action_checkout::RULE_ID;
pub(super) const GITHUB_ACTIONS_NO_REQUIRED_PR_PATH_FILTERS: &str =
    github_actions_no_required_pr_path_filters::RULE_ID;
pub(super) const GITHUB_ACTIONS_JOB_PERMISSIONS: &str = github_actions_job_permissions::RULE_ID;
pub(super) const GITHUB_ACTIONS_REUSABLE_WORKFLOW_PERMISSIONS: &str =
    github_actions_reusable_workflow_permissions::RULE_ID;
pub(super) const GITHUB_ACTIONS_MAX_INLINE_SCRIPT_LINES: &str =
    github_actions_max_inline_script_lines::RULE_ID;
pub(super) const GITHUB_ACTIONS_STEP_TIMEOUTS: &str = github_actions_step_timeouts::RULE_ID;
pub(super) const GITHUB_ACTIONS_NO_INSTA_SNAPSHOT_UPDATES: &str =
    github_actions_no_insta_snapshot_updates::RULE_ID;
pub(super) const GITHUB_ACTIONS_PINNED_HASH: &str = github_actions_pinned_hash::RULE_ID;
pub(super) const GITHUB_ACTIONS_RUN_COMMAND_POLICY: &str =
    github_actions_run_command_policy::RULE_ID;
pub(super) const GITHUB_ACTIONS_WORKFLOW_SCRIPT_PATHS: &str =
    github_actions_workflow_script_paths::RULE_ID;
pub(super) const GITHUB_ACTIONS_SCRIPT_EXPRESSIONS: &str =
    github_actions_script_expressions::RULE_ID;
pub(super) const GITHUB_ACTIONS_CHECKOUT_CREDENTIALS: &str =
    github_actions_checkout_credentials::RULE_ID;
pub(super) const GITHUB_ACTIONS_DOCKER_HOST_PORTS: &str = github_actions_docker_host_ports::RULE_ID;
pub(super) const GITHUB_ACTIONS_NO_POLL_WAIT_JOB: &str =
    github_actions_workflow_files::no_poll_wait_job::RULE_ID;
pub(super) const GITHUB_ACTIONS_PR_DIFF_RANGE: &str =
    github_actions_workflow_files::pr_diff_range::RULE_ID;
pub(super) const GITHUB_ACTIONS_VITEST_PROJECT_SELECTION: &str =
    github_actions_vitest_project_selection::RULE_ID;
pub(super) const GITHUB_ACTIONS_DOWNLOAD_INTEGRITY: &str =
    github_actions_download_integrity::RULE_ID;
pub(super) const GITHUB_ACTIONS_TEST_TIMEOUT_LITERALS: &str =
    github_actions_test_timeout_literals::RULE_ID;
