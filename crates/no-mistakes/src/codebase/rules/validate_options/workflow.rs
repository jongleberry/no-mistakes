use super::RuleValidator;
use crate::codebase::rules;

pub(super) const VALIDATORS: &[RuleValidator] = &[
    (rules::container_image_policy::RULE_ID, |rule, context| {
        (rules::rule_set::actions().container_image_policy.validate)(rule, context)
    }),
    (rules::docker_build_secrets::RULE_ID, |rule, context| {
        (rules::rule_set::actions().docker_build_secrets.validate)(rule, context)
    }),
    (
        rules::github_actions_reusable_workflow_permissions::RULE_ID,
        |rule, context| {
            (rules::rule_set::actions()
                .reusable_workflow_permissions
                .validate)(rule, context)
        },
    ),
    (
        rules::github_actions_runner_policy::RULE_ID,
        |rule, context| (rules::rule_set::actions().runner_policy.validate)(rule, context),
    ),
    (
        rules::github_actions_action_timeout_pair::RULE_ID,
        |rule, context| (rules::rule_set::actions().action_timeout_pair.validate)(rule, context),
    ),
    (
        rules::github_actions_composite_step_schema::RULE_ID,
        |rule, context| (rules::rule_set::actions().composite_step_schema.validate)(rule, context),
    ),
    (
        rules::github_actions_consistent_action_pins::RULE_ID,
        |rule, context| (rules::rule_set::actions().consistent_action_pins.validate)(rule, context),
    ),
    (
        rules::github_actions_job_permissions::RULE_ID,
        |rule, context| (rules::rule_set::actions().job_permissions.validate)(rule, context),
    ),
    (
        rules::github_actions_job_timeouts::RULE_ID,
        |rule, context| (rules::rule_set::actions().job_timeouts.validate)(rule, context),
    ),
    (
        rules::github_actions_local_action_checkout::RULE_ID,
        |rule, context| (rules::rule_set::actions().local_action_checkout.validate)(rule, context),
    ),
    (
        rules::github_actions_pinned_hash::RULE_ID,
        |rule, context| (rules::rule_set::actions().pinned_hash.validate)(rule, context),
    ),
    (
        rules::github_actions_secret_allowlist::RULE_ID,
        |rule, context| (rules::rule_set::actions().secret_allowlist.validate)(rule, context),
    ),
    (
        rules::github_actions_step_timeouts::RULE_ID,
        |rule, context| (rules::rule_set::actions().step_timeouts.validate)(rule, context),
    ),
    (rules::test_correspondence::RULE_ID, |rule, _| {
        rules::test_correspondence::validate(rule)
    }),
    (rules::vitest_ci_path_coverage::RULE_ID, |rule, context| {
        let options: rules::vitest_ci_path_coverage::Options = rule.strict_rule_options()?;
        let reads_projects = options.include_vitest_project_globs.unwrap_or(true);
        explicit_projects(
            options.explicit_projects_only && reads_projects,
            rule,
            context,
        )
    }),
    (rules::vitest_project_mapping::RULE_ID, |rule, context| {
        let options: rules::vitest_project_mapping::Options = rule.strict_rule_options()?;
        explicit_projects(options.explicit_projects_only, rule, context)
    }),
    (rules::vitest_test_correspondence::RULE_ID, |rule, _| {
        (rules::rule_set::testing()
            .vitest_test_correspondence
            .validate)(rule)
    }),
];

use super::ValidationContext;
use crate::config::v2::schema::RuleDef;
use anyhow::Result;

fn explicit_projects(
    required: bool,
    rule: &RuleDef,
    context: &ValidationContext<'_>,
) -> Result<()> {
    if required {
        rules::vitest_project_catalog::required_explicit_projects(
            context.root,
            context.config,
            &rule.rule,
        )?;
    }
    Ok(())
}
