use super::{decode, NoOptions, RuleValidator};
use crate::codebase::rules;
use crate::playwright::rules as playwright;

pub(super) const VALIDATORS: &[RuleValidator] = &[
    (
        rules::GITHUB_ACTIONS_NO_INSTA_SNAPSHOT_UPDATES,
        decode::<NoOptions>,
    ),
    (rules::MARKDOWN_MERMAID_VALIDATION, decode::<NoOptions>),
    (rules::cross_module::NEVER_REEXPORTS, decode::<NoOptions>),
    (rules::PNPM_OVERRIDES_BAN, decode::<NoOptions>),
    (rules::NEXTJS_NO_API_ROUTES, decode::<NoOptions>),
    (rules::NEXTJS_NO_CACHING, decode::<NoOptions>),
    (
        rules::REACT_NO_NESTED_BUTTONS_AND_LINKS,
        decode::<NoOptions>,
    ),
    (rules::REACT_NO_SHARED_PENDING_ID, decode::<NoOptions>),
    (
        rules::TERRAFORM_IAM_NO_UNDOCUMENTED_WILDCARDS,
        decode::<NoOptions>,
    ),
    (rules::test_no_duplicate_bodies::RULE_ID, |rule, context| {
        rule.strict_rule_options::<no_mistakes_testing_engine::test_no_duplicate_bodies::Options>(
        )?;
        if context.config.rule_has_effective_target(rule) {
            rules::test_no_duplicate_bodies::selection::validate_include(rule)?;
        }
        Ok(())
    }),
    (rules::TEST_NO_UNMOCKED_DYNAMIC_IMPORTS, decode::<NoOptions>),
    (playwright::PLAYWRIGHT_COVERAGE, decode::<NoOptions>),
    (playwright::PLAYWRIGHT_UNIQUE_TEST_IDS, decode::<NoOptions>),
    (playwright::PLAYWRIGHT_UNIQUE_HTML_IDS, decode::<NoOptions>),
    (
        playwright::PLAYWRIGHT_PREFER_TEST_ID_LOCATORS,
        decode::<NoOptions>,
    ),
    ("assert-no-fetch", decode::<NoOptions>),
];
