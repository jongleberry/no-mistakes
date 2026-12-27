use super::RuleDef;

pub(super) fn rule_has_effective_test_target(rule: &RuleDef) -> bool {
    (rule_supports_mock_test_targets(&rule.rule)
        && (!rule.tests.vitest.is_empty() || !rule.tests.bun.is_empty()))
        || (rule_supports_playwright_test_targets(&rule.rule) && !rule.tests.playwright.is_empty())
}

fn rule_supports_mock_test_targets(rule_id: &str) -> bool {
    matches!(
        rule_id,
        "integration-test-no-mocks" | "test-no-unmocked-dynamic-imports"
    )
}

fn rule_supports_playwright_test_targets(rule_id: &str) -> bool {
    matches!(
        rule_id,
        "integration-test-no-mocks"
            | "test-no-unmocked-dynamic-imports"
            | "playwright-coverage"
            | "playwright-unique-test-ids"
            | "playwright-unique-html-ids"
            | "playwright-prefer-test-id-locators"
            | "playwright-test-flow"
    )
}

/// Whether any code of `rule_id` reads the names in `tests.<runner>`. The rules
/// listed here read a runner without taking a target from it.
pub(crate) fn rule_reads_runner(rule_id: &str, runner: &str) -> bool {
    match runner {
        "bun" => rule_supports_mock_test_targets(rule_id),
        "vitest" => {
            rule_supports_mock_test_targets(rule_id)
                || matches!(rule_id, "test-no-retries" | "playwright-no-serial")
        }
        "playwright" => {
            rule_supports_playwright_test_targets(rule_id)
                || matches!(
                    rule_id,
                    "forbidden-dependencies" | "required-entrypoint-reachability"
                )
        }
        _ => false,
    }
}

/// The `tests` selectors that give `rule_id` a target.
pub(crate) fn supported_test_targets(rule_id: &str) -> Vec<&'static str> {
    [
        ("tests.bun", rule_supports_mock_test_targets(rule_id)),
        ("tests.vitest", rule_supports_mock_test_targets(rule_id)),
        (
            "tests.playwright",
            rule_supports_playwright_test_targets(rule_id),
        ),
    ]
    .into_iter()
    .filter_map(|(selector, supported)| supported.then_some(selector))
    .collect()
}

fn rule_supports_playwright_apps_fanout(rule_id: &str) -> bool {
    matches!(
        rule_id,
        "playwright-coverage"
            | "playwright-unique-test-ids"
            | "playwright-unique-html-ids"
            | "playwright-prefer-test-id-locators"
            | "playwright-test-flow"
    )
}

/// Unbound Playwright analysis rules still apply when `tests.playwright.apps`
/// binds each Playwright project to a frontend app. Generic test rules that
/// happen to accept a `tests.playwright` list do not fan out over `apps`.
pub(super) fn rule_has_playwright_apps_target(
    rule: &RuleDef,
    config: &super::NoMistakesConfig,
) -> bool {
    rule_supports_playwright_apps_fanout(&rule.rule)
        && rule.tests.playwright.is_empty()
        && !config.tests.playwright.apps.is_empty()
}
