use crate::{codebase, config};
use codebase::rules::strict_package_layout::{check, RULE_ID};
use config::v2::{
    schema::{RuleDef, RuleScope},
    NoMistakesConfig,
};
use no_mistakes_register_quality::path_layout::strict_package_layout::check_with_files;
use std::path::PathBuf;

fn fixture(path: &str) -> PathBuf {
    let mut parts = path.splitn(3, '/');
    let category = parts.next().unwrap_or(path);
    let sub = parts.next().unwrap_or("");
    let rest = parts.next().unwrap_or("");
    let mut p = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases")
        .join(category)
        .join(sub)
        .join("fixture");
    if !rest.is_empty() {
        p = p.join(rest);
    }
    codebase::ts_resolver::normalize_path(&p)
}

fn config_with_yaml(yaml: &str) -> NoMistakesConfig {
    let mut config = NoMistakesConfig::default();
    config.rules.push(RuleDef {
        rule: RULE_ID.to_string(),
        scope: Some(RuleScope::Repository),
        options: serde_yaml::from_str(yaml).unwrap(),
        ..Default::default()
    });
    config
}

#[test]
fn check_with_files_returns_same_as_check() {
    let root = fixture("rules/strict-package-layout/fail");
    let config_path = root.join(".no-mistakes.yml");
    let config = config::v2::load_v2_config(&root, Some(&config_path)).unwrap();
    let files = codebase::ts_source::discover_files(&root, &[]);
    let a = check(&root, &config).unwrap();
    let b = check_with_files(&root, &config, &files).unwrap();
    assert_eq!(a, b);
}

#[test]
fn check_with_files_no_config_returns_empty() {
    let tmp = tempfile::tempdir().unwrap();
    let config = NoMistakesConfig::default();
    let findings = check_with_files(tmp.path(), &config, &[]).unwrap();
    assert!(findings.is_empty());
}

#[test]
fn findings_are_sorted() {
    let root = fixture("rules/strict-package-layout/fail");
    let config_path = root.join(".no-mistakes.yml");
    let config = config::v2::load_v2_config(&root, Some(&config_path)).unwrap();
    let findings = check(&root, &config).unwrap();
    for i in 1..findings.len() {
        assert!(findings[i - 1] <= findings[i]);
    }
}

#[test]
fn config_yaml_round_trip() {
    let config = config_with_yaml(
        r#"
packages:
  - root: queues
    sourceExtension: .mts
    allowedRootFiles: [package.json]
    allowedSubdirs: [enqueues]
"#,
    );
    assert!(config.rule_configured(RULE_ID));
}
