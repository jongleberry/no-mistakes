use super::RuleValidator;
use crate::codebase::rules;

pub(super) const VALIDATORS: &[RuleValidator] = &[
    (rules::cross_module::COMPONENT_SPREADS, |rule, _| {
        rules::cross_module::selector_options(rule).map(drop)
    }),
    (rules::DEPENDABOT_COOLDOWN_POLICY, |rule, _| {
        rules::dependabot_cooldown_policy::compile_options(&rule.strict_rule_options()?).map(drop)
    }),
    (
        rules::github_actions_checkout_credentials::RULE_ID,
        |rule, _| {
            rules::github_actions_checkout_credentials::validate_options(
                &rule.strict_rule_options()?,
            )
        },
    ),
    (rules::CSHARP_MAX_LINES_PER_FILE, |rule, context| {
        rules::csharp_max_lines_per_file::prepared::PreparedRule::new(
            &rule.strict_rule_options()?,
            context.root,
            &[],
        )
        .map(drop)
    }),
    (rules::SWIFT_MAX_LINES_PER_FILE, |rule, context| {
        rules::swift_max_lines_per_file::prepared::PreparedRule::new(
            &rule.strict_rule_options()?,
            context.root,
            &[],
        )
        .map(drop)
    }),
    (rules::REQUIRE_STORYBOOK_STORIES, |rule, context| {
        rules::require_storybook_stories::types::validate_options(&rule.strict_rule_options()?)?;
        if context.config.rule_has_effective_target(rule) {
            rules::require_storybook_stories::runner::validate_target(rule)?;
        }
        Ok(())
    }),
    (rules::REQUIRED_COMPANION_IMPORTS, |rule, _| {
        rules::required_companion_imports::validate_options(&rule.strict_rule_options()?).map(drop)
    }),
    (rules::REQUIRED_DOC_SECTION, |rule, _| {
        rules::required_local_docs::doc_section::compile_options(&rule.strict_rule_options()?)
            .map(drop)
    }),
    (rules::UNCONSTRUCTED_ERROR_CLASS, |rule, _| {
        rule.strict_rule_options::<rules::unconstructed_error_class::config::Options>()?
            .test_file_matcher()
            .map(drop)
    }),
];
