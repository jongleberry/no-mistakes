use super::fixtures::{assert_value, check_with_files, config};
use std::path::PathBuf;
// Output cases moved to cli_rra_snapshot_structured_config_policy.
use super::*;
use std::path::Path;

fn fixture_root(name: &str) -> PathBuf {
    no_mistakes_rule_kernel::paths::normalize_path(
        &Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/structured-config-policy")
            .join(name),
    )
}

#[test]
fn reports_unreadable_structured_config_paths() {
    let root = fixture_root("fixture");
    let files = vec![root.join("config")];
    let findings = check_with_files(
        &root,
        &config(
            r#"
policies:
  - files: [config]
    requiredKeys: [runtime.version]
"#,
        ),
        &files,
    )
    .unwrap();

    assert_eq!(findings.len(), 1, "{findings:?}");
    assert_eq!(findings[0].target.as_deref(), Some("unanalyzable"));
}

#[test]
fn value_assertions_pass_for_matching_values() {
    let root = fixture_root("fixture");
    let value: serde_yaml::Value = serde_yaml::from_str(
        r#"
enabled: true
count: 2
files: ["**/*.ts"]
allowBuilds:
  sharp: true
  esbuild: false
entry:
  severity: error
"#,
    )
    .unwrap();
    let assertions = [
        ValueAssertion {
            key: "enabled".to_string(),
            kind: Some(AssertionKind::Boolean),
            ..Default::default()
        },
        ValueAssertion {
            key: "count".to_string(),
            kind: Some(AssertionKind::PositiveNumber),
            ..Default::default()
        },
        ValueAssertion {
            key: "files".to_string(),
            kind: Some(AssertionKind::StringArray),
            ..Default::default()
        },
        ValueAssertion {
            key: "files.[]".to_string(),
            kind: Some(AssertionKind::NotSingleFile),
            ..Default::default()
        },
        ValueAssertion {
            key: "allowBuilds".to_string(),
            kind: Some(AssertionKind::RecordOfBoolean),
            ..Default::default()
        },
        ValueAssertion {
            key: "entry".to_string(),
            kind: Some(AssertionKind::ObjectShape),
            required_values: [(
                "severity".to_string(),
                serde_yaml::Value::String("error".to_string()),
            )]
            .into_iter()
            .collect(),
            ..Default::default()
        },
    ];

    for assertion in assertions {
        let findings = assert_value("app.yml", &value, &assertion).unwrap();
        assert!(findings.is_empty(), "{root:?} {findings:?}");
    }
}

#[test]
fn assertion_enums_clone_eq_and_debug() {
    assert_eq!(MatchMode::All, MatchMode::default());
    assert_ne!(MatchMode::All, MatchMode::Any);
    assert_eq!(AssertionKind::Boolean, AssertionKind::Boolean);
    assert_eq!(AssertionKind::EqualsFile, AssertionKind::EqualsFile);
    assert_eq!(
        AssertionKind::AncestorOverrideSubset,
        AssertionKind::AncestorOverrideSubset
    );
    let _ = PolicyWhen::default();
    assert_eq!(WhenKind::Object, WhenKind::Object);
    assert!(!when::policy_applies(
        &serde_yaml::Value::Mapping(Default::default()),
        &[PolicyWhen::default()],
    ));
    let _ = format!(
        "{:?}{:?}{:?}{:?}{:?}{:?}",
        MatchMode::All,
        MatchMode::Any,
        AssertionKind::ObjectShape,
        AssertionKind::EqualsFile,
        AssertionKind::AncestorOverrideSubset,
        WhenKind::Object,
    );
}

#[test]
fn validate_rejects_ambiguous_or_empty_when_entries() {
    let valid = config(
        r#"
policies:
  - files: [package.json]
    when:
      - keyPath: [exports, "./*"]
        kind: object
"#,
    );
    assert!(valid.validate().is_ok());

    let both = config(
        r#"
policies:
  - files: [package.json]
    when:
      - key: exports
        keyPath: [exports, "./*"]
"#,
    );
    assert!(both
        .validate()
        .unwrap_err()
        .to_string()
        .contains("specify either `key` or `keyPath`, not both"));

    let neither = config(
        r#"
policies:
  - files: [package.json]
    when:
      - kind: object
"#,
    );
    assert!(neither
        .validate()
        .unwrap_err()
        .to_string()
        .contains("requires `key` or a non-empty `keyPath`"));
}
