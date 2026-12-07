use super::{
    expand_matrix_for_paths, literal_matrix_survives, ComparisonBudget, Expansion, LiteralSurvival,
};
use crate::runner_policy::tests::fixture_root;
use serde_yaml::{Mapping, Value};

fn expand_matrix(job: &Mapping) -> Result<Expansion<'_>, String> {
    expand_matrix_for_paths(job, &[])
}

fn fixture_case(name: &str) -> Mapping {
    let path = fixture_root().join("matrix").join("enumeration.yml");
    let source = std::fs::read_to_string(path).unwrap();
    let cases: Value = serde_yaml::from_str(&source).unwrap();
    cases[name].as_mapping().unwrap().clone()
}

#[test]
fn exclusions_keep_only_192_of_576_rows() {
    let job = fixture_case("excluded-product");
    let rows = expand_matrix(&job).unwrap().rows;
    assert_eq!(rows.len(), 192);
    assert!(rows
        .iter()
        .all(|row| row["runner"].as_str() == Some("fleet-small")));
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
    for case in ["uncertain-first", "definite-first"] {
        let job = fixture_case(case);
        let expanded = expand_matrix(&job).unwrap();
        let runners: Vec<_> = expanded
            .rows
            .iter()
            .map(|row| row["runner"].as_str())
            .collect();
        assert_eq!(
            runners,
            [Some("fleet-small"), Some("fleet-large")],
            "{case}"
        );
        assert!(expanded.reason.is_none(), "{case}: {:?}", expanded.reason);
    }

    let job = fixture_case("reintroduced");
    let rows = expand_matrix(&job).unwrap().rows;
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0]["runner"].as_str(), Some("fleet-small"));
    assert_eq!(rows[1]["runner"].as_str(), Some("fleet-large"));
    assert!(!rows[1].contains_key("replica"));

    let job = fixture_case("case-alias");
    let rows = expand_matrix(&job).unwrap().rows;
    assert_eq!(rows.len(), 2);
    assert!(rows
        .iter()
        .all(|row| row["runner"].as_str() == Some("fleet-small")));
}

#[test]
fn row_storage_budget_accounts_for_keys_comparisons_and_retained_rows() {
    use super::{base_matrix_rows, matrix_entry_pairs, RowBudget, ROW_ENTRY_BYTES};

    let matrix: Mapping = serde_yaml::from_str("x: [1]").unwrap();
    for bytes in [1, 2] {
        let reason = base_matrix_rows(
            &matrix,
            &mut RowBudget(bytes),
            &mut ComparisonBudget::default(),
        )
        .unwrap_err();
        assert!(reason.contains("row byte budget"), "{bytes}: {reason}");
    }

    let comparison: Value = serde_yaml::from_str("x: 1").unwrap();
    for bytes in [0, ROW_ENTRY_BYTES + 1] {
        let reason = matrix_entry_pairs(&comparison, "exclude", &mut RowBudget(bytes)).unwrap_err();
        assert!(reason.contains("row byte budget"), "{bytes}: {reason}");
    }
}

#[test]
fn include_budget_applies_to_originals_overlays_and_standalone_combinations() {
    use super::{apply_includes, Expansion, RowBudget, MAX_MATRIX_ROWS, ROW_ENTRY_BYTES};

    let original = Value::from(1);
    let row: super::Row<'_> = [(std::sync::Arc::from("x"), &original)]
        .into_iter()
        .collect();
    let matching: Value = serde_yaml::from_str("[{x: 1}]").unwrap();
    let additional: Value = serde_yaml::from_str("[{x: 2}]").unwrap();
    for (rows, include, bytes, expected) in [
        (vec![row.clone()], &matching, 0, "row byte budget"),
        (
            vec![row.clone()],
            &matching,
            ROW_ENTRY_BYTES * 2 + 2,
            "row byte budget",
        ),
        (vec![], &additional, ROW_ENTRY_BYTES + 2, "row byte budget"),
        (
            vec![row; MAX_MATRIX_ROWS],
            &additional,
            usize::MAX,
            "static expansion limit",
        ),
    ] {
        let mut expansion = Expansion { rows, reason: None };
        let reason = apply_includes(
            &mut expansion,
            &[],
            Some(include),
            &[],
            &mut RowBudget(bytes),
            &mut ComparisonBudget::default(),
        )
        .unwrap_err();
        assert!(reason.contains(expected), "{bytes}: {reason}");
    }
}

#[test]
fn matrix_axis_limit_applies_to_single_choice_axes() {
    let matrix: Mapping = (0..=256)
        .map(|index| {
            (
                Value::from(format!("axis{index}")),
                Value::Sequence(vec![Value::from(1)]),
            )
        })
        .collect();
    let reason = super::base_matrix_rows(
        &matrix,
        &mut super::RowBudget(usize::MAX),
        &mut super::ComparisonBudget::default(),
    )
    .unwrap_err();
    assert!(reason.contains("axis limit"), "{reason}");
}

#[test]
fn include_row_budget_keeps_already_appended_candidates() {
    use super::{apply_includes, base_matrix_rows, ComparisonBudget, RowBudget, ROW_ENTRY_BYTES};

    let root = fixture_root();
    let source = std::fs::read_to_string(root.join("matrix/comparisons.yml")).unwrap();
    let cases: Value = serde_yaml::from_str(&source).unwrap();
    let matrix = cases["appended-array-before-later-include"]["strategy"]["matrix"]
        .as_mapping()
        .unwrap();
    let mut comparisons = ComparisonBudget::default();
    let base = base_matrix_rows(matrix, &mut RowBudget(usize::MAX), &mut comparisons).unwrap();
    let mut expanded = base.definite;
    let include_budget = ROW_ENTRY_BYTES * 6 + 2 * ("gate".len() + "runner".len());
    let reason = apply_includes(
        &mut expanded,
        &base.possible,
        matrix.get("include"),
        &[&["runner"]],
        &mut RowBudget(include_budget),
        &mut comparisons,
    )
    .unwrap_err();
    assert!(reason.contains("row byte budget"));
    assert_eq!(expanded.rows.len(), 2);
    assert_eq!(expanded.rows[0]["runner"].as_str(), Some("fleet-small"));
    assert!(expanded.rows[1]["runner"].is_sequence());
}

#[test]
fn literal_survival_distinguishes_products_empty_axes_and_include_uncertainty() {
    let parse = |yaml: &str| serde_yaml::from_str::<Mapping>(yaml).unwrap();
    assert!(matches!(
        literal_matrix_survives(&parse("{}")),
        Ok(LiteralSurvival::Exists)
    ));
    assert!(literal_matrix_survives(&parse("strategy: 1")).is_err());
    assert!(matches!(
        literal_matrix_survives(&parse("strategy: {matrix: {include: [{runner: fleet}]}}")),
        Ok(LiteralSurvival::Exists)
    ));
    assert!(matches!(
        literal_matrix_survives(&parse(
            "strategy: {matrix: {runner: [fleet], include: invalid}}"
        )),
        Ok(LiteralSurvival::ExistsWithUncertainty(_))
    ));
    assert!(matches!(
        literal_matrix_survives(&parse(
            "strategy: {matrix: {runner: [fleet], exclude: [{runner: fleet}]}}"
        )),
        Ok(LiteralSurvival::Empty)
    ));
    assert!(matches!(
        literal_matrix_survives(&parse("strategy: {matrix: {runner: []}}")),
        Err(reason) if reason.contains("no combinations")
    ));
}

#[test]
fn matrix_expansion_preserves_prior_uncertainty_when_include_analysis_fails() {
    let job: Mapping = serde_yaml::from_str(
        "strategy: {matrix: {runner: [fleet], exclude: [{runner: '${{ inputs.runner }}'}], include: invalid}}",
    ).unwrap();
    let expanded = expand_matrix_for_paths(&job, &[&["runner"]]).unwrap();
    let reason = expanded.reason.unwrap();
    assert!(
        reason.contains("exclude` compares a dynamic matrix value"),
        "{reason}"
    );
    assert!(
        reason.contains("include` is not a static sequence"),
        "{reason}"
    );
    assert!(expanded.rows.is_empty());
}
