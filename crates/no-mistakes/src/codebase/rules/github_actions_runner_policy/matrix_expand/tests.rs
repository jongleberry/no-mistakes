use super::expand_matrix;
use crate::codebase::rules::github_actions_runner_policy::RULE_ID;
use serde_yaml::{Mapping, Value};

fn fixture_case(name: &str) -> Mapping {
    let path = crate::test_support::rule_fixture_root(RULE_ID)
        .join("matrix")
        .join("enumeration.yml");
    let source = std::fs::read_to_string(path).unwrap();
    let cases: Value = serde_yaml::from_str(&source).unwrap();
    cases[name].as_mapping().unwrap().clone()
}

#[test]
fn exclusions_keep_only_192_of_576_rows() {
    let job = fixture_case("excluded-product");
    let rows = expand_matrix(&job).unwrap();
    assert_eq!(rows.len(), 192);
    assert!(rows.iter().all(|row| row["runner"].as_str() == Some("fleet-small")));
}

#[test]
fn retained_rows_and_traversal_work_have_separate_caps() {
    for (name, expected) in [
        ("too-many-rows", "exceeds static expansion limit"),
        ("too-much-work", "exceeds static expansion work limit"),
    ] {
        let reason = expand_matrix(&fixture_case(name)).unwrap_err();
        assert!(reason.contains(expected), "{name}: {reason}");
    }
}

#[test]
fn pruning_preserves_exclusion_precedence_and_include_originals() {
    let reason = expand_matrix(&fixture_case("uncertain-first")).unwrap_err();
    assert!(reason.contains("dynamic matrix value"), "{reason}");

    let rows = expand_matrix(&fixture_case("reintroduced")).unwrap();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0]["runner"].as_str(), Some("fleet-small"));
    assert_eq!(rows[1]["runner"].as_str(), Some("fleet-large"));
    assert!(!rows[1].contains_key("replica"));

    let rows = expand_matrix(&fixture_case("case-alias")).unwrap();
    assert_eq!(rows.len(), 2);
    assert!(rows.iter().all(|row| row["runner"].as_str() == Some("fleet-small")));
}
