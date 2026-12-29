use super::*;
use no_mistakes_core::config::v2::{
    load_v2_config,
    schema::{RuleDef, RuleScope},
    NoMistakesConfig,
};
use std::path::PathBuf;

fn fixture() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/postgres/status-lifecycle")
}

fn rule_configs() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-status-with-lifecycle-timestamps/configs")
}

#[test]
fn adapter_applies_path_filter_and_validates_options_before_reading_catalog() {
    crate::tests::install_for_test();
    let root = fixture();
    let files = [root.join("schema.sql")];
    let main = load_v2_config(&root, Some(&rule_configs().join("main.yml"))).unwrap();
    assert_eq!(check_with_files(&root, &main, &files).unwrap().len(), 5);

    let missed = load_v2_config(&root, Some(&rule_configs().join("include-misses.yml"))).unwrap();
    assert!(check_with_files(&root, &missed, &files).unwrap().is_empty());

    let mut invalid = NoMistakesConfig::default();
    invalid.rules.push(RuleDef {
        rule: RULE_ID.to_string(),
        scope: Some(RuleScope::Repository),
        options: serde_yaml::from_str("schemaCatalogPath: missing.json\n").unwrap(),
        ..Default::default()
    });
    let error = check_with_files(&root, &invalid, &[])
        .unwrap_err()
        .to_string();
    assert!(
        error.contains("option statusColumns: must not be empty"),
        "{error}"
    );
}
