use super::RuleValidator;
use crate::codebase::rules;
use crate::playwright::rules as playwright;

pub(super) const VALIDATORS: &[RuleValidator] = &[
    (playwright::PLAYWRIGHT_TEST_FLOW, |rule, _| {
        rule.strict_rule_options::<playwright::test_flow::Options>()?
            .compile_policy()
            .map(drop)
    }),
    (
        rules::github_actions_docker_host_ports::RULE_ID,
        |rule, context| (rules::rule_set::actions().docker_host_ports.validate)(rule, context),
    ),
    (rules::csharp_no_async_void_delegate::RULE_ID, |rule, _| {
        rules::csharp_no_async_void_delegate::compile_options(rule.strict_rule_options()?).map(drop)
    }),
    (
        rules::github_actions_cache_setup_policy::RULE_ID,
        |rule, context| (rules::rule_set::actions().cache_setup_policy.validate)(rule, context),
    ),
    (
        rules::github_actions_download_integrity::RULE_ID,
        |rule, context| (rules::rule_set::actions().download_integrity.validate)(rule, context),
    ),
    (rules::GITHUB_ACTIONS_ENV_POLICY, |rule, context| {
        (rules::rule_set::actions().env_policy.validate)(rule, context)
    }),
    (rules::GITHUB_ACTIONS_NO_POLL_WAIT_JOB, |rule, context| {
        (rules::rule_set::actions().no_poll_wait_job.validate)(rule, context)
    }),
    (rules::GITHUB_ACTIONS_PR_DIFF_RANGE, |rule, context| {
        (rules::rule_set::actions().pr_diff_range.validate)(rule, context)
    }),
    (rules::GITHUB_ACTIONS_RUN_COMMAND_POLICY, |rule, context| {
        (rules::rule_set::actions().run_command_policy.validate)(rule, context)
    }),
    (
        rules::GITHUB_ACTIONS_WORKFLOW_SCRIPT_PATHS,
        |rule, context| (rules::rule_set::actions().workflow_script_paths.validate)(rule, context),
    ),
    (
        rules::github_actions_script_expressions::RULE_ID,
        |rule, context| (rules::rule_set::actions().script_expressions.validate)(rule, context),
    ),
    (
        rules::github_actions_test_timeout_literals::RULE_ID,
        |rule, context| (rules::rule_set::actions().test_timeout_literals.validate)(rule, context),
    ),
    (
        rules::github_actions_vitest_project_selection::RULE_ID,
        |rule, context| {
            (rules::rule_set::actions().vitest_project_selection.validate)(rule, context)
        },
    ),
    (rules::markdown_child_links::RULE_ID, |rule, _| {
        rules::markdown_child_links::compile_groups(&rule.strict_rule_options()?).map(drop)
    }),
    (rules::no_raw_ephemeral_port::RULE_ID, |rule, _| {
        rules::no_raw_ephemeral_port::compile_options(rule.strict_rule_options()?).map(drop)
    }),
    (rules::no_single_enqueue_in_loop::RULE_ID, |rule, _| {
        rules::no_single_enqueue_in_loop::options::validate(&rule.strict_rule_options()?).map(drop)
    }),
    (rules::no_sparse_checkout::RULE_ID, |rule, _| {
        rules::no_sparse_checkout::compile_options(rule.strict_rule_options()?).map(drop)
    }),
    (rules::no_test_git_sha::RULE_ID, |rule, _| {
        rules::no_test_git_sha::compile_options(rule.strict_rule_options()?).map(drop)
    }),
    (rules::postgres_held_client::RULE_ID, |rule, _| {
        rules::postgres_held_client::validate_options(rule)
    }),
    (
        rules::queue_no_enqueue_in_transaction::RULE_ID,
        |rule, _| rules::queue_no_enqueue_in_transaction::validate_options(rule),
    ),
    (rules::swift_no_raw_print::RULE_ID, |rule, _| {
        rules::swift_no_raw_print::compile_options(rule.strict_rule_options()?).map(drop)
    }),
    (
        rules::swift_no_unguarded_darwin_import::RULE_ID,
        |rule, _| {
            rules::swift_no_unguarded_darwin_import::compile_options(rule.strict_rule_options()?)
                .map(drop)
        },
    ),
    (rules::swift_viewmodel_main_actor::RULE_ID, |rule, _| {
        rules::swift_viewmodel_main_actor::compile_options(rule.strict_rule_options()?).map(drop)
    }),
    (
        rules::github_actions_max_inline_script_lines::RULE_ID,
        |rule, context| {
            (rules::rule_set::actions().max_inline_script_lines.validate)(rule, context)
        },
    ),
    (rules::markdown_reachability::RULE_ID, |rule, _| {
        rules::markdown_reachability::validate_options(&rule.strict_rule_options()?).map(drop)
    }),
];
