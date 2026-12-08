use super::super::comparison::ComparisonBudget;
use super::super::{Expansion, Row, RowBudget, ROW_ENTRY_BYTES};
use super::{apply_includes, retain_after_base_limit};
use crate::runner_policy::tests::fixture_root;
use serde_yaml::Value;
use std::sync::Arc;

#[test]
fn final_runner_overlay_keeps_rows_completed_before_budget_exhaustion() {
    let path = fixture_root().join("matrix/include-row-budget.yml");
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

#[test]
fn capped_include_fallback_retains_only_rows_with_a_provably_unchanged_runner() {
    let root = fixture_root();
    let source = std::fs::read_to_string(root.join("matrix/include-projection.yml")).unwrap();
    let cases: Value = serde_yaml::from_str(&source).unwrap();
    let case = &cases["after-exclusion-cap"];
    let row = Row::from([(Arc::from("axis"), &case["original"]["axis"])]);
    let paths: &[&[&str]] = &[&["runner"]];
    for (name, row_bytes, survives) in [
        ("compatible", 1024, false),
        ("incompatible", 1024, true),
        ("unknown", 1024, false),
        ("invalid", 1024, false),
        ("incompatible", 0, false),
    ] {
        let mut expanded = Expansion {
            rows: vec![row.clone()],
            reason: Some("exclusion limit".into()),
        };
        retain_after_base_limit(
            &mut expanded,
            Some(&case[name]),
            paths,
            &mut RowBudget(row_bytes),
            &mut ComparisonBudget::default(),
        );
        assert_eq!(expanded.rows.len(), usize::from(survives), "{name}");
        if survives {
            assert_eq!(expanded.rows[0], row, "{name}");
        }
        assert_eq!(expanded.reason.as_deref(), Some("exclusion limit"));
    }
}

#[test]
fn early_include_limit_retains_only_rows_with_original_runner_roots() {
    let root = fixture_root();
    let source = std::fs::read_to_string(root.join("matrix/include-row-budget.yml")).unwrap();
    let cases: Value = serde_yaml::from_str(&source).unwrap();
    let case = &cases["runner-roots-at-early-limit"];
    for (name, include, budget, expected, reason) in [
        ("anchored", "include", 136, true, "row byte budget"),
        ("unfinished", "include", 136, false, "row byte budget"),
        (
            "anchored",
            "malformed-include",
            1024,
            false,
            "non-mapping entry",
        ),
    ] {
        let row: Row<'_> = case[name]
            .as_mapping()
            .unwrap()
            .into_iter()
            .map(|(key, value)| (Arc::from(key.as_str().unwrap()), value))
            .collect();
        let mut expanded = Expansion {
            rows: vec![row.clone()],
            reason: None,
        };
        let error = apply_includes(
            &mut expanded,
            &[],
            Some(&case[include]),
            &[&["runner"]],
            &mut RowBudget(budget),
            &mut ComparisonBudget::default(),
        )
        .unwrap_err();
        assert!(error.contains(reason), "{name}: {error}");
        assert_eq!(
            expanded.rows,
            if expected { vec![row] } else { Vec::new() },
            "{name}"
        );
    }
}

#[test]
fn retain_after_base_limit_keeps_unrelated_includes_and_filters_dynamic_items() {
    let val = Value::from("fleet-denied");
    let anchored: Row<'_> = [(Arc::from("runner"), &val)].into_iter().collect();
    let unrelated_include: Value = serde_yaml::from_str("[{extra: 1}]").unwrap();
    let mut expanded = Expansion {
        rows: vec![anchored.clone()],
        reason: Some("work limit".into()),
    };
    retain_after_base_limit(
        &mut expanded,
        Some(&unrelated_include),
        &[&["runner"]],
        &mut RowBudget(1024),
        &mut ComparisonBudget::default(),
    );
    assert_eq!(expanded.rows, vec![anchored]);

    let axis_val = Value::from("linux");
    let unanchored: Row<'_> = [(Arc::from("os"), &axis_val)].into_iter().collect();
    let dynamic_include: Value =
        serde_yaml::from_str("['${{ fromJSON(inputs.extra) }}', {os: linux, runner: fleet-small}]")
            .unwrap();
    let mut expanded = Expansion {
        rows: vec![unanchored],
        reason: Some("work limit".into()),
    };
    retain_after_base_limit(
        &mut expanded,
        Some(&dynamic_include),
        &[&["runner"]],
        &mut RowBudget(1024),
        &mut ComparisonBudget::default(),
    );
    assert!(expanded.rows.is_empty());
}
