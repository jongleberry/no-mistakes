use super::{fact_plan_for_consumers, PlaywrightFactConsumers};
use std::path::Path;

#[test]
fn flow_only_fallback_plan_uses_the_configured_test_inventory() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/check-runner/playwright-test-flow/fixture");
    let root = root.canonicalize().unwrap();
    let config = serde_yaml::from_str(include_str!(
        "../../../../../test-cases/check-runner/playwright-test-flow/fixture/.no-mistakes.yml"
    ))
    .unwrap();
    let plan = fact_plan_for_consumers(
        &root,
        None,
        &config,
        PlaywrightFactConsumers::default(),
        None,
    )
    .unwrap()
    .unwrap();
    assert!(plan.flow_tests().contains(&root.join("e2e/flow.spec.ts")));
    assert!(!plan
        .flow_tests()
        .contains(&root.join("other/outside.spec.ts")));
    assert_eq!(plan.paths().count(), 0);
    assert!(plan.file(&root.join("other/outside.spec.ts")).is_none());
}

#[test]
fn empty_playwright_plan_returns_before_building_a_snapshot() {
    let source = include_str!("../fact_plan.rs");
    let early = source
        .find("return Ok(None)")
        .expect("empty playwright plan returns before discovery");
    let walk = source
        .find("VisiblePathSnapshot::new")
        .expect("standalone callers still build a snapshot after the empty return");
    assert!(
        early < walk,
        "empty playwright config must return before VisiblePathSnapshot::new"
    );
}

#[test]
fn fact_plan_validates_targeted_playwright_config_names() {
    use no_mistakes_core::config::v2::schema::{RuleDef, RuleScope, RuleTestTargets, StringOrList};
    use no_mistakes_core::config::v2::NoMistakesConfig;

    let root =
        crate::test_support::playwright_fixture_path(&["playwright-configs", "multi-config"]);
    let mut config = NoMistakesConfig {
        rules: vec![RuleDef {
            rule: crate::playwright_rules::PLAYWRIGHT_COVERAGE.to_string(),
            scope: Some(RuleScope::Repository),
            tests: RuleTestTargets {
                playwright: vec!["missing".to_string()],
                ..RuleTestTargets::default()
            },
            ..RuleDef::default()
        }],
        ..NoMistakesConfig::default()
    };
    config.tests.playwright.configs = Some(StringOrList::Many(vec![
        "playwright.config.mts".to_string(),
        "playwright.storybook.config.mts".to_string(),
    ]));

    let error = match crate::playwright_rules::fact_plan(&root, None, &config) {
        Ok(_) => panic!("expected targeted Playwright config validation error"),
        Err(error) => error,
    };

    assert!(error
        .to_string()
        .contains("no Playwright config found with name missing"));
}

#[test]
fn fact_plan_merges_test_id_attributes_for_shared_target_files() {
    let root = no_mistakes_core::codebase::ts_resolver::normalize_path(
        &std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/codebase/staged-playwright/fixture"),
    );
    let config = no_mistakes_core::config::v2::load_v2_config(&root, None).unwrap();

    let plan = crate::playwright_rules::fact_plan(&root, None, &config)
        .unwrap()
        .unwrap();
    let file_plan = plan
        .file(&root.join("tests/multi.spec.ts"))
        .expect("shared test file settings");
    let attributes = file_plan.merged_test_id_attributes();

    assert_eq!(attributes, vec!["data-a".to_string(), "data-b".to_string()]);
    assert_eq!(file_plan.selector_extraction_count(), 2);
}
