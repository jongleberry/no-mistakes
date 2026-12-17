use super::{enabled_rule_options, numeric_allow_shrink_violations, AllowShrinkViolation};
use std::collections::BTreeMap;
use std::path::Path;

fn map(entries: &[(&str, Option<u64>)]) -> BTreeMap<String, Option<u64>> {
    entries
        .iter()
        .map(|(key, max)| ((*key).to_string(), *max))
        .collect()
}

#[test]
fn reports_a_raised_entry_and_a_new_entry_above_the_default() {
    let violations = numeric_allow_shrink_violations(
        &map(&[("a.yml#x", Some(20))]),
        &map(&[("a.yml#x", Some(25)), ("b.yml#y", Some(12))]),
        10,
    );
    assert_eq!(
        violations,
        vec![
            AllowShrinkViolation::Raised {
                key: "a.yml#x".to_string(),
                from: Some(20),
                to: Some(25),
            },
            AllowShrinkViolation::NewAboveDefault {
                key: "b.yml#y".to_string(),
                to: Some(12),
                default_max: 10,
            },
        ]
    );
}

#[test]
fn lowering_removing_and_new_entries_within_the_default_pass() {
    let base = map(&[("a.yml#x", Some(25)), ("c.yml#z", Some(20))]);
    let head = map(&[("a.yml#x", Some(20)), ("d.yml#w", Some(10))]);
    assert!(numeric_allow_shrink_violations(&base, &head, 10).is_empty());
}

#[test]
fn an_exemption_is_above_a_numeric_ceiling() {
    let violations = numeric_allow_shrink_violations(
        &map(&[("a.yml#x", Some(20))]),
        &map(&[("a.yml#x", None), ("b.yml#y", None)]),
        10,
    );
    assert_eq!(violations.len(), 2);
    assert!(matches!(
        &violations[0],
        AllowShrinkViolation::Raised { to: None, .. }
    ));
    assert!(matches!(
        &violations[1],
        AllowShrinkViolation::NewAboveDefault { to: None, .. }
    ));
}

#[test]
fn commented_jsonc_keeps_enabled_applications_in_document_order() {
    let document = r#"{
      // timeout policy
      "rules": [
        {"rule": "other", "options": {"maxMinutes": 1}},
        {
          "rule": "github-actions-job-timeouts",
          "enabled": false,
          "options": {"maxMinutes": 30}
        },
        {
          "rule": "github-actions-job-timeouts",
          "options": {"allowOnlyShrinks": true, "maxMinutes": 10,}
        }
      ]
    }"#;
    let options = enabled_rule_options(
        document,
        Path::new(".no-mistakes.jsonc"),
        "github-actions-job-timeouts",
    )
    .unwrap();
    assert_eq!(options.len(), 1);
    assert_eq!(
        options[0]["allowOnlyShrinks"],
        serde_yaml::Value::Bool(true)
    );
}

#[test]
fn replacing_an_exemption_with_a_ceiling_is_a_shrink() {
    let violations = numeric_allow_shrink_violations(
        &map(&[("a.yml#x", None)]),
        &map(&[("a.yml#x", Some(30))]),
        10,
    );
    assert!(violations.is_empty());
}
