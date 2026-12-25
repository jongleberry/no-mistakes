use super::{extract::*, Comparison};
use std::collections::BTreeSet;

fn extract_yaml_sequence(source: &str, key: &str) -> BTreeSet<String> {
    serde_yaml::from_str(source).map_or_else(
        |_| BTreeSet::new(),
        |value| extract_yaml_sequence_value(&value, key),
    )
}

#[test]
fn config_set_extractors_cover_edge_cases() {
    assert!(extract_yaml_sequence(":", "packages").is_empty());
    assert!(extract_yaml_sequence("packages: nope", "packages").is_empty());
    assert!(extract_yaml_sequence("updates: []", "updates.0.exclude").is_empty());
    assert_eq!(
        extract_yaml_sequence("packages:\n  - one\n  - 2\n", "packages"),
        BTreeSet::from(["one".to_string()])
    );

    assert!(extract_yaml_sequence("packages:\n  nested: []\n", "packages.0").is_empty());
}

#[test]
fn comparison_modes_cover_defaults_custom_messages_and_unknown_modes() {
    let left = ExtractedSet {
        file: "left.ts".to_string(),
        line: 1,
        values: BTreeSet::from(["api".to_string(), "web".to_string()]),
        issues: Vec::new(),
    };
    let right = ExtractedSet {
        file: "right.md".to_string(),
        line: 1,
        values: BTreeSet::from(["api".to_string()]),
        issues: Vec::new(),
    };

    let mut findings = Vec::new();
    super::comparison::compare(
        &left,
        &right,
        &Comparison {
            left: "left".to_string(),
            right: "right".to_string(),
            message: Some("sets differ".to_string()),
            ..Default::default()
        },
        &mut findings,
    );
    assert_eq!(findings.len(), 1);
    assert_eq!(findings[0].message, "sets differ");

    findings.clear();
    super::comparison::compare(
        &left,
        &right,
        &Comparison {
            left: "left".to_string(),
            right: "right".to_string(),
            mode: "unknown".to_string(),
            ..Default::default()
        },
        &mut findings,
    );
    assert!(findings.is_empty());
}
