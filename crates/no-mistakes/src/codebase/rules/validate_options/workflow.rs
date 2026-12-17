use super::{decode, RuleValidator};
use crate::codebase::rules;

pub(super) const VALIDATORS: &[RuleValidator] = &[
    (rules::container_image_policy::RULE_ID, |rule, _| {
        rules::container_image_policy::validate_rule(rule)
    }),
    (rules::docker_build_secrets::RULE_ID, |rule, _| {
        rules::docker_build_secrets::validate_rule(rule)
    }),
    (
        rules::github_actions_reusable_workflow_permissions::RULE_ID,
        decode::<rules::github_actions_reusable_workflow_permissions::Options>,
    ),
    (rules::github_actions_runner_policy::RULE_ID, |rule, _| {
        rules::github_actions_runner_policy::validate_rule(rule)
    }),
    (
        rules::github_actions_action_timeout_pair::RULE_ID,
        action_timeout_pair,
    ),
    (
        rules::github_actions_composite_step_schema::RULE_ID,
        composite_step_schema,
    ),
    (
        rules::github_actions_consistent_action_pins::RULE_ID,
        consistent_action_pins,
    ),
    (
        rules::github_actions_job_permissions::RULE_ID,
        job_permissions,
    ),
    (rules::github_actions_job_timeouts::RULE_ID, job_timeouts),
    (
        rules::github_actions_local_action_checkout::RULE_ID,
        decode::<rules::github_actions_local_action_checkout::Options>,
    ),
    (rules::github_actions_pinned_hash::RULE_ID, pinned_hash),
    (
        rules::github_actions_secret_allowlist::RULE_ID,
        secret_allowlist,
    ),
    (rules::github_actions_step_timeouts::RULE_ID, step_timeouts),
    (rules::test_correspondence::RULE_ID, |rule, _| {
        rules::test_correspondence::validate(rule)
    }),
    (
        rules::vitest_ci_path_coverage::RULE_ID,
        decode::<rules::vitest_ci_path_coverage::Options>,
    ),
    (
        rules::vitest_project_mapping::RULE_ID,
        decode::<rules::vitest_project_mapping::Options>,
    ),
    (
        rules::vitest_test_correspondence::RULE_ID,
        decode::<rules::vitest_test_correspondence::Options>,
    ),
];

use super::ValidationContext;
use crate::config::v2::schema::RuleDef;
use anyhow::Result;
use no_mistakes_rule_kernel::validate_options::{globs, includes, invalid, option};

fn action_timeout_pair(rule: &RuleDef, _: &ValidationContext<'_>) -> Result<()> {
    rules::github_actions_action_timeout_pair::validate_rule(rule)
}

fn composite_step_schema(rule: &RuleDef, _: &ValidationContext<'_>) -> Result<()> {
    let options: rules::github_actions_composite_step_schema::Options =
        rule.strict_rule_options()?;
    includes(&rule.rule, &options.include)
}

fn consistent_action_pins(rule: &RuleDef, _: &ValidationContext<'_>) -> Result<()> {
    let options: rules::github_actions_consistent_action_pins::Options =
        rule.strict_rule_options()?;
    globs(
        &rule.rule,
        "excludePaths",
        &options.exclude_paths,
        |pattern| pattern,
    )
}

fn pinned_hash(rule: &RuleDef, _: &ValidationContext<'_>) -> Result<()> {
    let options: rules::github_actions_pinned_hash::Options = rule.strict_rule_options()?;
    globs(
        &rule.rule,
        "excludePaths",
        &options.exclude_paths,
        |pattern| pattern,
    )
}

fn job_timeouts(rule: &RuleDef, context: &ValidationContext<'_>) -> Result<()> {
    let options: rules::github_actions_job_timeouts::Options = rule.strict_rule_options()?;
    if options.allow_only_shrinks && options.max_minutes.is_none() {
        return Err(invalid(
            &rule.rule,
            option("allowOnlyShrinks"),
            "requires maxMinutes",
        ));
    }
    if options.allow_only_shrinks && context.config.allow_shrink_check {
        validate_allow_shrink(rule, context)?;
    }
    if options.max_minutes == Some(0) {
        return Err(invalid(
            &rule.rule,
            option("maxMinutes"),
            "must be positive",
        ));
    }
    for (index, entry) in options.allow.iter().enumerate() {
        let path = option("allow").index(index);
        if !entry
            .job
            .rsplit_once('#')
            .is_some_and(|(file, job)| !file.trim().is_empty() && !job.trim().is_empty())
        {
            return Err(invalid(
                &rule.rule,
                path.key("job"),
                "must select a job as workflow-path#job-id",
            ));
        }
        if entry.max_minutes == Some(0) {
            return Err(invalid(
                &rule.rule,
                path.key("maxMinutes"),
                "must be positive",
            ));
        }
    }
    Ok(())
}

fn validate_allow_shrink(rule: &RuleDef, context: &ValidationContext<'_>) -> Result<()> {
    let Some(base) = context
        .config
        .allow_shrink_base
        .as_deref()
        .filter(|base| !base.trim().is_empty())
    else {
        return Err(invalid(
            &rule.rule,
            option("allowOnlyShrinks"),
            "requires check --base <ref> so the allow list can be compared with the merge base",
        ));
    };
    let Some(path) = context.config.loaded_config_path.0.as_deref() else {
        return Err(invalid(
            &rule.rule,
            option("allowOnlyShrinks"),
            "requires a loaded config file",
        ));
    };
    no_mistakes_rule_kernel::allow_shrink::read_config_at_merge_base(context.root, path, base)
        .map_err(|error| {
            invalid(
                &rule.rule,
                option("allowOnlyShrinks"),
                format!("cannot read the base config ({error:#})"),
            )
        })?;
    Ok(())
}

fn step_timeouts(rule: &RuleDef, _: &ValidationContext<'_>) -> Result<()> {
    let options: rules::github_actions_step_timeouts::Options = rule.strict_rule_options()?;
    rules::github_actions_step_timeouts::validation::validate_minutes(&options)
}

fn job_permissions(rule: &RuleDef, _: &ValidationContext<'_>) -> Result<()> {
    let options: rules::github_actions_job_permissions::Options = rule.strict_rule_options()?;
    rules::github_actions_job_permissions::validate_options(&options)
}

fn secret_allowlist(rule: &RuleDef, _: &ValidationContext<'_>) -> Result<()> {
    let options: rules::github_actions_secret_allowlist::Options = rule.strict_rule_options()?;
    rules::github_actions_secret_allowlist::validate_options(&options)
}
