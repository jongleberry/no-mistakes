use super::*;
use std::collections::BTreeSet;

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
    compare(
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
    compare(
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
