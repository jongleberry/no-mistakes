use super::fixtures::assert_value;
use super::*;

#[test]
fn value_assertions_cover_defensive_branches() {
    let value: serde_yaml::Value = serde_yaml::from_str(
        r#"
name: "@acme/api"
settings:
  severity: warn
items:
  - name: "@acme/web"
"#,
    )
    .unwrap();

    let findings = assert_value(
        "app.yml",
        &value,
        &ValueAssertion {
            key: "missing".to_string(),
            kind: Some(AssertionKind::StringArray),
            ..Default::default()
        },
    )
    .unwrap();
    assert!(findings[0].message.contains("required by assertion"));

    assert!(assert_value(
        "app.yml",
        &value,
        &ValueAssertion {
            key: "name".to_string(),
            ..Default::default()
        },
    )
    .unwrap()
    .is_empty());
    assert!(assert_value(
        "app.yml",
        &value,
        &ValueAssertion {
            kind: Some(AssertionKind::Boolean),
            ..Default::default()
        },
    )
    .unwrap()
    .is_empty());
    assert!(assert_value(
        "app.yml",
        &value,
        &ValueAssertion {
            key: "name".to_string(),
            kind: Some(AssertionKind::Equals),
            ..Default::default()
        },
    )
    .unwrap()
    .is_empty());
    assert!(assert_value(
        "app.yml",
        &value,
        &ValueAssertion {
            key: "items.0.name".to_string(),
            kind: Some(AssertionKind::StringPrefix),
            prefix: "@acme/".to_string(),
            ..Default::default()
        },
    )
    .unwrap()
    .is_empty());

    let invalid_glob = assert_value(
        "app.yml",
        &value,
        &ValueAssertion {
            key: "name".to_string(),
            kind: Some(AssertionKind::StringGlob),
            glob: "[".to_string(),
            ..Default::default()
        },
    )
    .unwrap();
    assert!(invalid_glob[0].message.contains("invalid glob"));

    let object_findings = assert_value(
        "app.yml",
        &value,
        &ValueAssertion {
            key: "settings".to_string(),
            kind: Some(AssertionKind::ObjectShape),
            required_keys: vec!["owner".to_string()],
            ..Default::default()
        },
    )
    .unwrap();
    assert!(object_findings[0].message.contains("object key `owner`"));

    let non_object = assert_value(
        "app.yml",
        &value,
        &ValueAssertion {
            key: "name".to_string(),
            kind: Some(AssertionKind::ObjectShape),
            ..Default::default()
        },
    )
    .unwrap();
    assert!(non_object[0].message.contains("must be an object"));

    for key in ["name.[]", "items.9", "name.0"] {
        let findings = assert_value(
            "app.yml",
            &value,
            &ValueAssertion {
                key: key.to_string(),
                kind: Some(AssertionKind::StringArray),
                ..Default::default()
            },
        )
        .unwrap();
        assert!(findings[0].message.contains("required by assertion"));
    }

    let non_string_prefix = assert_value(
        "app.yml",
        &value,
        &ValueAssertion {
            key: "settings".to_string(),
            kind: Some(AssertionKind::StringPrefix),
            prefix: "@acme/".to_string(),
            ..Default::default()
        },
    )
    .unwrap();
    assert!(non_string_prefix[0].message.contains("starting with"));

    assert!(assert_value(
        "app.yml",
        &value,
        &ValueAssertion {
            key: "settings".to_string(),
            kind: Some(AssertionKind::ObjectShape),
            required_keys: vec!["severity".to_string()],
            ..Default::default()
        },
    )
    .unwrap()
    .is_empty());

    let missing_required_value = assert_value(
        "app.yml",
        &value,
        &ValueAssertion {
            key: "settings".to_string(),
            kind: Some(AssertionKind::ObjectShape),
            required_values: [(
                "owner".to_string(),
                serde_yaml::Value::String("@acme/api".to_string()),
            )]
            .into_iter()
            .collect(),
            ..Default::default()
        },
    )
    .unwrap();
    assert!(missing_required_value[0]
        .message
        .contains("object key `owner`"));

    let wildcard_missing = assert_value(
        "app.yml",
        &serde_yaml::from_str(
            r#"
overrides:
  - files: ["**/*.ts"]
  - {}
"#,
        )
        .unwrap(),
        &ValueAssertion {
            key: "overrides.[].files".to_string(),
            kind: Some(AssertionKind::StringArray),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(wildcard_missing.len(), 1);
    assert!(wildcard_missing[0]
        .message
        .contains("required by assertion"));
}
