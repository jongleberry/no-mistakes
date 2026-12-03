use super::*;
use super::super::matrix_entry_pairs;
use crate::codebase::rules::github_actions_runner_policy::RULE_ID;

#[test]
fn final_include_only_reuses_complete_static_projections_within_budget() {
    let root = crate::test_support::rule_fixture_root(RULE_ID);
    let source = std::fs::read_to_string(root.join("matrix/include-projection.yml")).unwrap();
    let cases: Value = serde_yaml::from_str(&source).unwrap();
    let path: &[&str] = &["target", "runner"];
    let relevant = &[path];
    for name in ["missing-property", "dynamic-label", "dynamic-parent", "non-scalar-label"] {
        let pairs = matrix_entry_pairs(&cases[name], "include", &mut RowBudget(1024)).unwrap();
        assert!(
            complete_projection(&pairs, relevant, &mut LookupBudget::with_limit(1024), &mut RowBudget(1024))
                .unwrap().is_none(),
            "{name}",
        );
    }
    let pairs = matrix_entry_pairs(&cases["known"], "include", &mut RowBudget(1024)).unwrap();
    for limit in [0, 7, 8, 15] {
        let error = complete_projection(&pairs, relevant, &mut LookupBudget::with_limit(limit), &mut RowBudget(1024)).unwrap_err();
        assert!(error.contains("property lookup work limit"), "{limit}: {error}");
    }
    let error = complete_projection(&pairs, relevant, &mut LookupBudget::with_limit(1024), &mut RowBudget(0)).unwrap_err();
    assert!(error.contains("row byte budget"));
    let row = complete_projection(&pairs, relevant, &mut LookupBudget::with_limit(1024), &mut RowBudget(1024)).unwrap().unwrap();
    assert_eq!(row["target"]["runner"].as_str(), Some("fleet-large"));
}

#[test]
fn last_referenced_overlay_ignores_metadata_and_preserves_unknown_keys() {
    let root = crate::test_support::rule_fixture_root(RULE_ID);
    let source = std::fs::read_to_string(root.join("matrix/include-projection.yml")).unwrap();
    let cases: Value = serde_yaml::from_str(&source).unwrap();
    let path: &[&str] = &["target", "runner"];
    for (name, expected) in [
        ("metadata-later", Some(0)),
        ("unknown-later", Some(1)),
        ("no-target", None),
        ("merged-later", Some(1)),
    ] {
        let items = cases[name].as_sequence().unwrap();
        assert_eq!(last_referenced_overlay(items, &[path], &mut LookupBudget::with_limit(1024)).unwrap(), expected, "{name}");
    }
    let items = cases["metadata-later"].as_sequence().unwrap();
    assert!(last_referenced_overlay(items, &[path], &mut LookupBudget::with_limit(0)).is_err());
}
