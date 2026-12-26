//! Rule ids shared by the core that dispatches a rule and the crate that evaluates it.

pub const BASH_EMPTY_ARRAY_NOUNSET: &str = "bash-empty-array-nounset";
pub const CONTAINER_IMAGE_POLICY: &str = "container-image-policy";
pub const DOCKER_BUILD_SECRETS: &str = "docker-build-secrets";
pub const GH_API_ARGUMENT_SAFETY: &str = "gh-api-argument-safety";
pub const GITHUB_ACTIONS_ACTION_INPUT_POLICY: &str = "github-actions-action-input-policy";
pub const GITHUB_ACTIONS_ACTION_TIMEOUT_PAIR: &str = "github-actions-action-timeout-pair";
pub const GITHUB_ACTIONS_CACHE_KEY_POLICY: &str = "github-actions-cache-key-policy";
pub const GITHUB_ACTIONS_CACHE_SETUP_POLICY: &str = "github-actions-cache-setup-policy";
pub const GITHUB_ACTIONS_CHECKOUT_CREDENTIALS: &str = "github-actions-checkout-credentials";
pub const GITHUB_ACTIONS_COMPOSITE_STEP_SCHEMA: &str = "github-actions-composite-step-schema";
pub const GITHUB_ACTIONS_CONSISTENT_ACTION_PINS: &str = "github-actions-consistent-action-pins";
pub const GITHUB_ACTIONS_DOCKER_HOST_PORTS: &str = "github-actions-docker-host-ports";
pub const GITHUB_ACTIONS_DOWNLOAD_INTEGRITY: &str = "github-actions-download-integrity";
pub const GITHUB_ACTIONS_ENV_POLICY: &str = "github-actions-env-policy";
pub const GITHUB_ACTIONS_JOB_PERMISSIONS: &str = "github-actions-job-permissions";
pub const GITHUB_ACTIONS_JOB_TIMEOUTS: &str = "github-actions-job-timeouts";
pub const GITHUB_ACTIONS_LOCAL_ACTION_CHECKOUT: &str = "github-actions-local-action-checkout";
pub const GITHUB_ACTIONS_MAX_INLINE_SCRIPT_LINES: &str = "github-actions-max-inline-script-lines";
pub const GITHUB_ACTIONS_NO_INSTA_SNAPSHOT_UPDATES: &str =
    "github-actions-no-insta-snapshot-updates";
pub const GITHUB_ACTIONS_NO_POLL_WAIT_JOB: &str = "github-actions-no-poll-wait-job";
pub const GITHUB_ACTIONS_NO_REQUIRED_PR_PATH_FILTERS: &str =
    "github-actions-no-required-pr-path-filters";
pub const GITHUB_ACTIONS_PINNED_HASH: &str = "github-actions-pinned-hash";
pub const GITHUB_ACTIONS_PR_DIFF_RANGE: &str = "github-actions-pr-diff-range";
pub const GITHUB_ACTIONS_REUSABLE_WORKFLOW_PERMISSIONS: &str =
    "github-actions-reusable-workflow-permissions";
pub const GITHUB_ACTIONS_RUNNER_POLICY: &str = "github-actions-runner-policy";
pub const GITHUB_ACTIONS_RUN_COMMAND_POLICY: &str = "github-actions-run-command-policy";
pub const GITHUB_ACTIONS_SCRIPT_EXPRESSIONS: &str = "github-actions-script-expressions";
pub const GITHUB_ACTIONS_SECRET_ALLOWLIST: &str = "github-actions-secret-allowlist";
pub const GITHUB_ACTIONS_STEP_TIMEOUTS: &str = "github-actions-step-timeouts";
pub const GITHUB_ACTIONS_TEST_TIMEOUT_LITERALS: &str = "github-actions-test-timeout-literals";
pub const GITHUB_ACTIONS_VITEST_PROJECT_SELECTION: &str = "github-actions-vitest-project-selection";
pub const GITHUB_ACTIONS_WORKFLOW_SCRIPT_PATHS: &str = "github-actions-workflow-script-paths";
pub const WORKFLOW_TOPOLOGY_POLICY: &str = "workflow-topology-policy";
pub const ZSH_READONLY_PARAMETER: &str = "zsh-readonly-parameter";

pub const JOB_TIMEOUTS_DEFAULT_INCLUDE: &[&str] =
    &[".github/workflows/**/*.yml", ".github/workflows/**/*.yaml"];
