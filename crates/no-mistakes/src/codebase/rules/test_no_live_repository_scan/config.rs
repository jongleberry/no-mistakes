pub(in crate::codebase::rules) use no_mistakes_rules_testing::test_no_live_repository_scan::config::{
    Enumerator, Language, Options, RuntimeAsset, UnresolvedRoot,
};

use super::RULE_ID;
use crate::codebase::dependencies::graph::GraphBuildPlan;
use crate::config::v2::NoMistakesConfig;

pub fn has_typescript_application(config: &NoMistakesConfig) -> bool {
    config.rule_applications(RULE_ID).into_iter().any(|rule| {
        rule.try_rule_options::<Options>()
            .ok()
            .is_none_or(|opts| opts.language == Language::Typescript)
    })
}

pub fn has_rust_application(config: &NoMistakesConfig) -> bool {
    config.rule_applications(RULE_ID).into_iter().any(|rule| {
        matches!(
            rule.try_rule_options::<Options>(),
            Ok(opts) if opts.language == Language::Rust
        )
    })
}

pub fn has_native_application(config: &NoMistakesConfig) -> bool {
    config.rule_applications(RULE_ID).into_iter().any(|rule| {
        matches!(
            rule.try_rule_options::<Options>(),
            Ok(opts) if opts.language.is_native()
        )
    })
}

pub(crate) fn graph_plan(config: &NoMistakesConfig) -> Option<GraphBuildPlan> {
    has_typescript_application(config).then(|| {
        let mut plan = GraphBuildPlan::imports_and_workspace();
        plan.calls = true;
        plan.mock_boundaries = true;
        plan.value_import_selectors = true;
        plan
    })
}

/// True when a TypeScript application names no roots, which selects every Vitest project.
pub(crate) fn uses_default_roots(config: &NoMistakesConfig) -> bool {
    config.rule_applications(RULE_ID).into_iter().any(|rule| {
        rule.try_rule_options::<Options>()
            .is_ok_and(|opts| opts.language == Language::Typescript && opts.roots.is_none())
    })
}

/// True when an application selects Vitest roots, so the catalog must be prepared.
pub fn vitest_roots_configured(config: &NoMistakesConfig) -> bool {
    // File roots also execute under the configured Vitest aliases and setup files.
    if config.tests.vitest.configs.is_some() && has_typescript_application(config) {
        return true;
    }
    config.rule_applications(RULE_ID).iter().any(|application| {
        if application
            .options
            .get("language")
            .and_then(serde_yaml::Value::as_str)
            == Some("rust")
        {
            return false;
        }
        application
            .options
            .get("roots")
            .and_then(serde_yaml::Value::as_sequence)
            .is_none_or(|roots| roots.iter().any(|root| root.get("vitest").is_some()))
    })
}
