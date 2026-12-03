use super::super::comparison::ComparisonBudget;
use super::super::{Expansion, ROW_ENTRY_BYTES, Row, RowBudget};
use super::apply_includes;
use crate::codebase::rules::github_actions_runner_policy::RULE_ID;
use serde_yaml::Value;
use std::sync::Arc;

#[test]
fn final_runner_overlay_keeps_rows_completed_before_budget_exhaustion() {
    let path =
        crate::test_support::rule_fixture_root(RULE_ID).join("matrix/include-row-budget.yml");
    let source = std::fs::read_to_string(path).unwrap();
    let cases: Value = serde_yaml::from_str(&source).unwrap();
    let case = &cases["final-runner-overlay"];
    let values = case["strategy"]["matrix"]["axis"].as_sequence().unwrap();
    let rows: Vec<Row<'_>> = values
        .iter()
        .map(|value| [(Arc::<str>::from("axis"), value)].into_iter().collect())
        .collect();
    let include = &case["strategy"]["matrix"]["include"];
    let paths: &[&[&str]] = &[&["runner"]];
    let row_budget = 9 * ROW_ENTRY_BYTES + ("note".len() + "runner".len()) * 2;
    let mut expanded = Expansion { rows, reason: None };
    let mut comparisons = ComparisonBudget::default();

    let error = apply_includes(
        &mut expanded,
        &[],
        Some(include),
        paths,
        &mut RowBudget(row_budget),
        &mut comparisons,
    )
    .unwrap_err();

    assert!(error.contains("row byte budget"));
    assert_eq!(expanded.rows.len(), 1);
    assert_eq!(expanded.rows[0]["axis"].as_str(), Some("a"));
    assert_eq!(expanded.rows[0]["runner"].as_str(), Some("fleet-denied"));
}
