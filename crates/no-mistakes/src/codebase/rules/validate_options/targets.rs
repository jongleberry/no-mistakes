use crate::config::source_locations::ConfigPath;
use crate::config::v2::schema::{rule_reads_runner, supported_test_targets, RuleDef};
use crate::config::v2::NoMistakesConfig;

/// `reactTraits` turns this check on, so its entry needs no target.
pub(in crate::codebase::rules) const ASSERT_NO_FETCH: &str = "assert-no-fetch";

/// Why an enabled entry selects nothing, or names a runner its rule never reads.
#[doc(hidden)]
pub fn rule_target_errors(config: &NoMistakesConfig, rule: &RuleDef) -> Vec<(ConfigPath, String)> {
    let runners: Vec<_> = [
        ("bun", &rule.tests.bun),
        ("vitest", &rule.tests.vitest),
        ("playwright", &rule.tests.playwright),
        ("dotnet", &rule.tests.dotnet),
        ("swift", &rule.tests.swift),
    ]
    .into_iter()
    .filter(|(_, names)| !names.is_empty())
    .map(|(runner, _)| runner)
    .collect();
    if rule.rule != ASSERT_NO_FETCH && !config.rule_has_effective_target(rule) {
        return vec![(ConfigPath::default(), missing_target(rule, &runners))];
    }
    runners
        .into_iter()
        .filter(|runner| !rule_reads_runner(&rule.rule, runner))
        .map(|runner| {
            (
                ConfigPath::default().key("tests").key(runner),
                format!("sets `tests.{runner}`, which this rule never reads, so it selects nothing; remove it"),
            )
        })
        .collect()
}

fn missing_target(rule: &RuleDef, runners: &[&str]) -> String {
    let mut detail = "has no target, so it never runs".to_string();
    if !runners.is_empty() {
        let selectors: Vec<_> = runners
            .iter()
            .map(|runner| format!("`tests.{runner}`"))
            .collect();
        detail.push_str("; this rule cannot be targeted with ");
        detail.push_str(&selectors.join(" or "));
    } else if !rule.include.is_empty() {
        detail.push_str("; `include` only narrows a target");
    }
    detail.push_str("; add `scope: repository` or `projects`");
    for selector in supported_test_targets(&rule.rule) {
        detail.push_str(&format!(" or `{selector}`"));
    }
    detail
}
