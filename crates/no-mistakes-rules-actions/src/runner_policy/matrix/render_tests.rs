use super::{render_rows_with_budgets, RunsOn};
use crate::runner_policy::matrix::{parse_template, resolve_runs_on};
use crate::runner_policy::matrix_expand::expand_matrix_for_paths;
use crate::runner_policy::tests::fixture_root;
use serde_yaml::Value;
use std::collections::BTreeSet;

#[test]
fn missing_nested_property_work_is_bounded_after_a_known_row() {
    let root = fixture_root();
    let source = std::fs::read_to_string(root.join("matrix/lookup-budget.yml")).unwrap();
    let cases: Value = serde_yaml::from_str(&source).unwrap();
    let job = cases["lookup-budget"].as_mapping().unwrap();
    let expanded = expand_matrix_for_paths(job, &[]).unwrap();
    let segments = parse_template(job["runs-on"].as_str().unwrap()).unwrap();

    assert!(matches!(
        render_rows_with_budgets(expanded, &segments, usize::MAX, 24),
        RunsOn::Partial { labels, reason }
            if labels == BTreeSet::from(["fleet-known".to_owned()])
                && reason.contains("property lookup")
    ));
}

#[test]
fn composite_array_operand_is_unanalyzable_but_keeps_static_rows() {
    let root = fixture_root();
    let source = std::fs::read_to_string(root.join("matrix/comparisons.yml")).unwrap();
    let cases: Value = serde_yaml::from_str(&source).unwrap();
    let job = cases["composite-array-operand"].as_mapping().unwrap();

    assert!(matches!(
        resolve_runs_on(job, &job["runs-on"]),
        RunsOn::Partial { labels, reason }
            if labels == BTreeSet::from(["fleet-fleet-small".to_owned()])
                && reason.contains("not a static scalar")
    ));
}

#[test]
fn terminal_string_scan_still_uses_budget_when_output_is_full() {
    let root = fixture_root();
    let source = std::fs::read_to_string(root.join("matrix/lookup-budget.yml")).unwrap();
    let cases: Value = serde_yaml::from_str(&source).unwrap();
    let job = cases["lookup-budget"].as_mapping().unwrap();
    let expanded = expand_matrix_for_paths(job, &[]).unwrap();
    let segments = parse_template(job["runs-on"].as_str().unwrap()).unwrap();

    assert!(matches!(
        render_rows_with_budgets(expanded, &segments, 0, 18),
        RunsOn::Unanalyzable(reason) if reason.contains("property lookup")
    ));
}
