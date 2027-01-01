use super::RuleValidator;
use crate::codebase::rules;

pub(super) const VALIDATORS: &[RuleValidator] = &[
    (rules::cross_module::COMPONENT_SPREADS, |rule, _| {
        rules::cross_module::validate_component_spreads(rule)
    }),
    (rules::DEPENDABOT_COOLDOWN_POLICY, |rule, _| {
        rules::dependabot_cooldown_policy::compile_options(&rule.strict_rule_options()?).map(drop)
    }),
    (
        rules::github_actions_checkout_credentials::RULE_ID,
        |rule, context| (rules::rule_set::actions().checkout_credentials.validate)(rule, context),
    ),
    (rules::CSHARP_MAX_LINES_PER_FILE, |rule, context| {
        (rules::rule_set::quality()
            .csharp
            .validate_max_lines_per_file)(rule, context.root)
    }),
    (rules::SWIFT_MAX_LINES_PER_FILE, |rule, context| {
        (rules::rule_set::quality().swift.validate_max_lines_per_file)(rule, context.root)
    }),
    (rules::REQUIRE_STORYBOOK_STORIES, |rule, context| {
        (rules::rule_set::web().storybook_validate_options)(rule, context.config)
    }),
    (rules::REQUIRED_COMPANION_IMPORTS, |rule, _| {
        (rules::rule_set::quality()
            .ts_graph
            .validate_required_companion_imports)(rule)
    }),
    (rules::REQUIRED_DOC_SECTION, |rule, _| {
        (rules::rule_set::quality()
            .docs
            .validate_required_doc_section)(rule)
    }),
    (rules::UNCONSTRUCTED_ERROR_CLASS, |rule, _| {
        rules::unconstructed_error_class::validate_rule(rule)
    }),
];
