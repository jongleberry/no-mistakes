use super::*;
use no_mistakes_core::config::v2::{
    load_v2_config,
    schema::{RuleDef, RuleScope},
    NoMistakesConfig,
};
use std::path::PathBuf;

fn fixture() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/postgres/column-requires-trigger")
}

fn config_path(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-column-requires-trigger/configs")
        .join(format!("{name}.yml"))
}

#[test]
fn adapter_applies_path_filter_and_validates_options_before_reading_catalog() {
    crate::tests::install_for_test();
    let root = fixture();
    let include_miss = load_v2_config(&root, Some(&config_path("include-miss"))).unwrap();
    assert!(check_with_files(&root, &include_miss, &[])
        .unwrap()
        .is_empty());

    let mut invalid = NoMistakesConfig::default();
    invalid.rules.push(RuleDef {
        rule: RULE_ID.to_string(),
        scope: Some(RuleScope::Repository),
        options: serde_yaml::from_str("requirements:\n  - column: updated_at\n    function: ' '\n")
            .unwrap(),
        ..Default::default()
    });
    let error = check_with_files(&root, &invalid, &[]).unwrap_err();
    assert!(
        error.to_string().contains("option function: required"),
        "{error}"
    );
}
