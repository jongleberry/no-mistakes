//! GitHub Actions, shell and Dockerfile rules, registered with the core rule set.

mod cache_key_policy;
mod commands;
mod container_image_policy;
pub(crate) mod docker_build_secrets;
pub(crate) mod gh_api_argument_safety;
mod job_timeouts;
mod policy;
mod shell_compatibility;
pub(crate) mod workflow_topology_policy;

use no_mistakes_core::codebase::rules::rule_set::{
    ActionsRule, ActionsRules, ListedErrorsRule, OptionlessRule, RunnerPolicyRule,
    WorkflowTopologyRule,
};
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rule_kernel::validate_options::includes;
use no_mistakes_rules_actions::rules;

fn only_findings(findings: Vec<RuleFinding>) -> AnalysisDiagnostics {
    AnalysisDiagnostics {
        findings,
        ..Default::default()
    }
}

pub(crate) static RULES: ActionsRules = ActionsRules {
    action_timeout_pair: policy::ACTION_TIMEOUT_PAIR,
    cache_setup_policy: policy::CACHE_SETUP_POLICY,
    checkout_credentials: policy::CHECKOUT_CREDENTIALS,
    consistent_action_pins: policy::CONSISTENT_ACTION_PINS,
    docker_host_ports: policy::DOCKER_HOST_PORTS,
    download_integrity: policy::DOWNLOAD_INTEGRITY,
    env_policy: policy::ENV_POLICY,
    job_permissions: policy::JOB_PERMISSIONS,
    local_action_checkout: policy::LOCAL_ACTION_CHECKOUT,
    no_poll_wait_job: policy::NO_POLL_WAIT_JOB,
    pinned_hash: commands::PINNED_HASH,
    pr_diff_range: commands::PR_DIFF_RANGE,
    reusable_workflow_permissions: commands::REUSABLE_WORKFLOW_PERMISSIONS,
    run_command_policy: commands::RUN_COMMAND_POLICY,
    script_expressions: commands::SCRIPT_EXPRESSIONS,
    secret_allowlist: commands::SECRET_ALLOWLIST,
    step_timeouts: commands::STEP_TIMEOUTS,
    vitest_project_selection: commands::VITEST_PROJECT_SELECTION,
    composite_step_schema: ActionsRule {
        validate: |rule, _| {
            let options: no_mistakes_rules_actions::composite_step_schema::Options =
                rule.strict_rule_options()?;
            includes(&rule.rule, &options.include)
        },
        diagnostics: |host, files, defer| {
            rules::composite_step_schema::check_with_files_and_sources_deferred(host, files, defer)
                .map(only_findings)
        },
    },
    job_timeouts: ActionsRule {
        validate: job_timeouts::validate,
        diagnostics: |host, files, defer| {
            rules::job_timeouts::check_with_files_and_sources_deferred(host, files, defer)
                .map(only_findings)
        },
    },
    max_inline_script_lines: ActionsRule {
        validate: |rule, _| {
            no_mistakes_rules_actions::max_inline_script_lines::validate_options(
                &rule.strict_rule_options()?,
            )
            .map(drop)
        },
        diagnostics: |host, files, defer| {
            rules::max_inline_script_lines::check_with_files_sources_and_deferred_suppression(
                host, files, defer,
            )
            .map(only_findings)
        },
    },
    test_timeout_literals: ActionsRule {
        validate: |rule, _| {
            rules::test_timeout_literals::validate_options(&rule.strict_rule_options()?).map(drop)
        },
        diagnostics: |host, files, defer| {
            rules::test_timeout_literals::check_with_files_and_sources(host, files, defer)
                .map(only_findings)
        },
    },
    workflow_script_paths: ActionsRule {
        validate: |rule, _| {
            no_mistakes_rules_actions::workflow_script_paths::options::compile(
                rule.strict_rule_options()?,
            )
            .map(drop)
        },
        diagnostics: |host, files, defer| {
            rules::workflow_script_paths::diagnostics_with_files_and_sources(host, files, defer)
        },
    },
    action_input_policy: ListedErrorsRule {
        collect_application_errors: |host, rule| {
            rules::action_input_policy::collect_application_errors(host, rule)
        },
        diagnostics: |host, files, defer| {
            rules::action_input_policy::check_with_files_and_sources(host, files, defer)
                .map(only_findings)
        },
    },
    cache_key_policy: ListedErrorsRule {
        collect_application_errors: |host, rule| {
            rules::cache_key_policy::collect_application_errors(host, rule)
        },
        diagnostics: |host, files, defer| {
            rules::cache_key_policy::diagnostics_with_files_and_sources(host, files, defer)
        },
    },
    no_required_pr_path_filters: ListedErrorsRule {
        collect_application_errors: |host, rule| {
            rules::no_required_pr_path_filters::collect_application_errors(host, rule)
        },
        diagnostics: |host, files, defer| {
            rules::no_required_pr_path_filters::diagnostics_with_files_and_sources(
                host, files, defer,
            )
        },
    },
    container_image_policy: ActionsRule {
        validate: |rule, _| no_mistakes_rules_actions::container_image_policy::validate_rule(rule),
        diagnostics: |host, files, defer| {
            no_mistakes_rules_actions::container_image_policy::evaluate(host, files, defer)
        },
    },
    docker_build_secrets: docker_build_secrets::RULE,
    gh_api_argument_safety: gh_api_argument_safety::RULE,
    bash_empty_array_nounset: shell_compatibility::BASH,
    zsh_readonly_parameter: shell_compatibility::ZSH,
    no_insta_snapshot_updates: OptionlessRule {
        diagnostics: |host, files, defer| {
            rules::no_insta_snapshot_updates::diagnostics_with_files_and_sources(host, files, defer)
        },
    },
    runner_policy: RunnerPolicyRule {
        validate: |rule, _| rules::runner_policy::validate_rule(rule),
        diagnostics: |host, files, defer| {
            rules::runner_policy::diagnostics_with_files_and_sources(host, files, defer)
        },
        diagnostics_with_coverage: |host, files, defer| {
            rules::runner_policy::diagnostics_with_coverage(host, files, defer)
        },
        compile_exclude_paths: rules::runner_policy::compile_exclude_paths,
        workflow_selected: |host, path, excluded| {
            rules::runner_policy::workflow_selected(host, path, excluded)
        },
        workflows_needing_runner_document: |host, files| {
            rules::runner_policy::workflows_needing_runner_document(host, files)
        },
        guard_selected_workflows: |host, files| {
            rules::runner_policy::guard_selected_workflows(host, files);
        },
        selector_paths: |host, rule| rules::runner_policy::selector_paths(host, rule),
    },
    workflow_topology_policy: WorkflowTopologyRule {
        validate: |rule, _| {
            no_mistakes_rules_actions::workflow_topology_policy::validate_options(
                &rule.strict_rule_options()?,
            )
            .map(drop)
        },
        diagnostics: workflow_topology_policy::diagnostics,
    },
    cache_key_policy_prepared: cache_key_policy::diagnostics_prepared,
    container_image_policy_prepared: container_image_policy::diagnostics_prepared,
    job_timeouts_partner_scope: rules::job_timeouts::partner_scope,
};
