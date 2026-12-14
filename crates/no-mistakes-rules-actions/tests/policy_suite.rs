pub(crate) use no_mistakes_rules_actions::download_integrity::gha_kind;

#[path = "policy_suite/common.rs"]
mod common;

#[path = "policy_suite/action_input_policy.rs"]
mod action_input_policy;
#[path = "policy_suite/cache_key_policy.rs"]
mod cache_key_policy;
#[path = "policy_suite/checkout_credentials.rs"]
mod checkout_credentials;
#[path = "policy_suite/env_policy.rs"]
mod env_policy;
#[path = "policy_suite/job_permissions.rs"]
mod job_permissions;
#[path = "policy_suite/no_poll_wait_job.rs"]
mod no_poll_wait_job;
#[path = "policy_suite/pr_diff_range.rs"]
mod pr_diff_range;
#[path = "policy_suite/runner_policy_matrix.rs"]
mod runner_policy_matrix;
#[path = "policy_suite/runner_policy_policy.rs"]
mod runner_policy_policy;
#[path = "policy_suite/runner_policy_scan.rs"]
mod runner_policy_scan;
#[path = "policy_suite/secret_allowlist.rs"]
mod secret_allowlist;
