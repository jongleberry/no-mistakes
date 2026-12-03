use super::{resolve_runs_on, RunsOn};
use crate::codebase::rules::github_actions_runner_policy::RULE_ID;
use serde_yaml::Value;
use std::collections::BTreeSet;

fn resolve_case(case: &str) -> RunsOn {
    let path = crate::test_support::rule_fixture_root(RULE_ID)
        .join("matrix")
        .join("comparisons.yml");
    let source = std::fs::read_to_string(path).unwrap();
    let cases: Value = serde_yaml::from_str(&source).unwrap();
    let job = cases[case].as_mapping().unwrap();
    resolve_runs_on(job, &job["runs-on"])
}

#[test]
fn compared_yaml_merges_make_matrix_resolution_unanalyzable() {
    for (case, entry) in [
        ("exclude-base-merge", "exclude"),
        ("include-nested-base-merge", "include"),
        ("exclude-compared-merge", "exclude"),
        ("include-tagged-merge", "include"),
    ] {
        assert!(
            matches!(resolve_case(case), RunsOn::Unanalyzable(reason)
                if reason.contains(entry) && reason.contains("YAML merge key")),
            "{case}"
        );
    }
}

#[test]
fn a_static_mismatch_overrides_an_unrelated_comparison_uncertainty() {
    for case in ["merge-mismatch", "dynamic-mismatch", "missing-exclude-key"] {
        assert!(
            matches!(resolve_case(case), RunsOn::Labels(labels)
                if labels == BTreeSet::from(["fleet-small".to_owned()])),
            "{case}"
        );
    }
    assert!(matches!(resolve_case("unrelated-include-array"), RunsOn::Array));
}

#[test]
fn static_matrix_comparisons_preserve_nested_shapes_and_original_rows() {
    for (case, expected) in [
        ("exclude-static-nested-match", vec!["fleet-small"]),
        ("exclude-static-nested-mismatch", vec!["fleet-large", "fleet-small"]),
        ("include-follows-original", vec!["fleet-small-later"]),
        ("include-excluded-combination", vec!["fleet-large-extra", "fleet-small"]),
    ] {
        assert!(
            matches!(resolve_case(case), RunsOn::Labels(labels)
                if labels == expected.iter().map(|value| (*value).to_owned()).collect()),
            "{case}"
        );
    }
}

#[test]
fn malformed_matrix_axes_and_entries_preserve_the_reason() {
    for (case, fragment) in [
        ("strategy-merge", "`strategy` uses a YAML merge key"),
        ("matrix-merge", "`strategy.matrix` uses a YAML merge key"),
        ("non-string-axis", "has a non-string key"),
        ("scalar-axis", "`strategy.matrix.runner` is not a static sequence"),
        ("scalar-include", "`strategy.matrix.include` is not a static sequence"),
        ("non-string-include-key", "`strategy.matrix.include` has a non-string key"),
        ("scalar-exclude-item", "contains a non-mapping entry"),
        ("scalar-exclude", "`strategy.matrix.exclude` is not a static sequence"),
        ("empty-axis", "produces no combinations"),
    ] {
        assert!(
            matches!(resolve_case(case), RunsOn::Unanalyzable(reason) if reason.contains(fragment)),
            "{case}"
        );
    }
}

#[test]
fn malformed_paths_and_unverified_scalar_values_are_not_runner_labels() {
    for (case, fragment) in [
        ("unclosed-template", "contains an unclosed"),
        ("missing-template-path", "cannot be resolved statically"),
        ("empty-template-property", "cannot be resolved statically"),
        ("unsupported-template-property", "cannot be resolved statically"),
        ("uncertain-large-number", "is not a static scalar"),
        ("uncertain-small-fraction", "is not a static scalar"),
    ] {
        assert!(
            matches!(resolve_case(case), RunsOn::Unanalyzable(reason) if reason.contains(fragment)),
            "{case}"
        );
    }
}

#[test]
fn partial_matrix_resolution_keeps_known_labels_and_first_unresolved_reason() {
    assert!(matches!(
        resolve_case("partial-unresolved-after-label"),
        RunsOn::Partial { labels, reason }
            if labels == BTreeSet::from(["fleet-large".to_owned(), "fleet-small".to_owned()])
                && reason.contains("not a static scalar")
    ));
    assert!(matches!(
        resolve_case("partial-all-unresolved"),
        RunsOn::Unanalyzable(reason) if reason.contains("not a static scalar")
    ));
}
