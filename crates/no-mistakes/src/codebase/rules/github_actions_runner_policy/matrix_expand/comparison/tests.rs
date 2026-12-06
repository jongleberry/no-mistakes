use super::*;
use crate::codebase::rules::github_actions_runner_policy::matrix::{LookupBudget, LookupError};

#[test]
fn comparison_work_accounts_for_repeated_data_without_reclassifying_it() {
    let exemplar = Value::String("tiny".into());
    let key: Arc<str> = "axis".into();
    let row = Row::from([(Arc::clone(&key), &exemplar)]);
    let pairs = [(Arc::clone(&key), &exemplar)];
    let mut budget = ComparisonBudget { remaining: 32, ..ComparisonBudget::default() };
    assert!(matches!(budget.entry(&row, &pairs, false), Ok(Match::Yes)));
    assert_eq!(budget.visited.len(), 1);
    assert_eq!(budget.remaining, 11);
    assert!(budget.entry(&row, &pairs, false).is_err());

    let payload = Value::String("x".repeat(128));
    let row = Row::from([(Arc::clone(&key), &payload)]);
    let pairs = [(key, &payload)];
    let mut budget = ComparisonBudget { remaining: 32, ..ComparisonBudget::default() };
    assert!(budget.entry(&row, &pairs, false).is_err());
    assert!(budget.visited.is_empty());
}

#[test]
fn comparison_classification_keeps_definite_mismatches_and_checks_overlays() {
    let gate: Arc<str> = Arc::from("gate");
    let runner: Arc<str> = Arc::from("runner");
    let dynamic = Value::String("${{ inputs.gate }}".into());
    let small = Value::String("fleet-small".into());
    let same = Value::String("fleet-small".into());
    let large = Value::String("fleet-large".into());
    let row = Row::from([(Arc::clone(&gate), &dynamic), (Arc::clone(&runner), &small)]);
    let mut budget = ComparisonBudget::default();
    let only_gate = [(Arc::clone(&gate), &small)];
    assert!(matches!(budget.entry(&row, &only_gate, false), Ok(Match::Uncertain("a dynamic matrix value"))));
    let mismatching_runner = [(gate, &small), (Arc::clone(&runner), &large)];
    assert!(matches!(budget.entry(&row, &mismatching_runner, false), Ok(Match::No)));
    assert!(budget.same_value(row.get(&runner), &small).unwrap());
    assert!(budget.same_value(row.get(&runner), &same).unwrap());
    assert!(!budget.same_value(row.get(&runner), &large).unwrap());
    assert!(!budget.same_value(None, &large).unwrap());

    let overlay = [(Arc::from("metadata"), &large)];
    assert!(matches!(budget.entry(&row, &overlay, true), Ok(Match::Yes)));
    assert!(matches!(budget.entry(&row, &overlay, false), Ok(Match::No)));
}


#[test]
fn empty_include_entries_still_consume_comparison_work() {
    let row = Row::new();
    let mut budget = ComparisonBudget { remaining: 1, ..ComparisonBudget::default() };
    assert!(matches!(budget.entry(&row, &[], true), Ok(Match::Yes)));
    assert!(budget.entry(&row, &[], true).is_err());
}

#[test]
fn nested_comparison_metadata_charges_each_child_before_inspection() {
    for (source, limit) in [("[value]", 1), ("{key: value}", 1), ("{key: value}", 5), ("!tag value", 1)] {
        let value: Value = serde_yaml::from_str(source).unwrap();
        let mut budget = ComparisonBudget { remaining: limit, ..ComparisonBudget::default() };
        assert!(budget.metadata(&value).is_err(), "{source} with limit {limit}");
        assert!(!budget.visited.contains_key(&std::ptr::from_ref(&value).addr()));
    }

    let left = Value::Bool(true);
    let right = Value::Bool(false);
    for limit in [0, 1, 2] {
        let mut budget = ComparisonBudget { remaining: limit, ..ComparisonBudget::default() };
        assert!(budget.same_value(Some(&&left), &right).is_err(), "{limit}");
    }
    let key: Arc<str> = Arc::from("g");
    let row = Row::from([(Arc::clone(&key), &left)]);
    let pairs = [(key, &right)];
    for limit in [1, 4] {
        let mut budget = ComparisonBudget { remaining: limit, ..ComparisonBudget::default() };
        assert!(budget.entry(&row, &pairs, true).is_err(), "{limit}");
    }
}

#[test]
fn fallback_axis_conflicts_use_static_equality_and_charge_lookup_work() {
    let allowed = Value::String("fleet-allowed".into());
    let denied = Value::String("fleet-denied".into());
    let dynamic = Value::String("${{ inputs.runner }}".into());
    let sequence = Value::Sequence(vec![dynamic.clone()]);
    let mut lookups = LookupBudget::with_limit(128);

    assert!(static_axis_conflict(&allowed, &denied, &mut lookups).unwrap());
    assert!(!static_axis_conflict(&allowed, &dynamic, &mut lookups).unwrap());
    assert!(!static_axis_conflict(&sequence, &denied, &mut lookups).unwrap());
    assert!(!static_axis_conflict(&Value::from(7), &Value::from(7.0), &mut lookups).unwrap());
    assert!(matches!(
        static_axis_conflict(&allowed, &denied, &mut LookupBudget::with_limit(1)),
        Err(LookupError::BudgetExceeded)
    ));
}

#[test]
fn expression_keys_do_not_make_nested_exclusions_definitely_miss() {
    use crate::codebase::rules::github_actions_runner_policy::{
        diagnostics_with_files_and_sources, RULE_ID,
    };
    use crate::codebase::ts_source::{FileInventory, SourceStore};
    use std::sync::Arc;

    let root = crate::test_support::rule_fixture_root(RULE_ID).join("matrix-membership-review");
    let files = [root.join(".github/workflows/nested-exclude-expression-keys.yml")];
    let sources = SourceStore::new(Arc::new(FileInventory::from_paths(&files)));
    for mode in ["advise", "ignore"] {
        let config = serde_yaml::from_str(&format!(r"
rules:
  - rule: github-actions-runner-policy
    scope: repository
    options:
      unanalyzable: {mode}
      allowedLabels: [fleet-allowed]
")).unwrap();
        let report = diagnostics_with_files_and_sources(&root, &config, &files, &sources, false)
            .unwrap();
        assert_eq!(report.findings.len(), 1, "{mode}: {:?}", report.findings);
        assert_eq!(report.findings[0].target.as_deref(), Some("independent-mismatch"));
        assert_eq!(report.advisories.len(), 2 * usize::from(mode == "advise"));
        assert!(report.advisories.iter().all(|finding| finding.message.contains("dynamic matrix key")));
    }
}

#[test]
fn fallback_object_conflicts_stop_at_dynamic_structure_and_work_limits() {
    let left: Value = serde_yaml::from_str("{ runner: fleet-denied }").unwrap();
    let right: Value = serde_yaml::from_str("{ runner: fleet-allowed }").unwrap();
    let mut lookups = LookupBudget::with_limit(512);
    assert!(static_axis_conflict(&left, &right, &mut lookups).unwrap());
    assert!(!static_axis_conflict(&left, &left, &mut lookups).unwrap());
    assert_eq!(
        static_axis_conflict(&left, &right, &mut LookupBudget::with_limit(1)),
        Err(LookupError::BudgetExceeded),
    );

    for uncertain in [
        "{ runner: '${{ inputs.runner }}' }",
        "{ '${{ inputs.key }}': fleet-allowed }",
        "{ '<<': { runner: fleet-allowed } }",
        "{ 1: fleet-allowed }",
        "!tag value",
    ] {
        let value: Value = serde_yaml::from_str(uncertain).unwrap();
        assert!(!static_axis_conflict(&left, &value, &mut lookups).unwrap(), "{uncertain}");
    }

    let deep = (0..128).fold(Value::Null, |child, _| Value::Sequence(vec![child]));
    assert!(!static_axis_conflict(&left, &deep, &mut lookups).unwrap());
}

#[test]
fn fallback_filters_keep_ordered_sequence_and_mapping_constraints() {
    let parse = |text| serde_yaml::from_str::<Value>(text).unwrap();
    for (original, filter, conflicts) in [
        ("{platform: linux, arch: x64}", "{platform: linux}", false),
        ("{platform: linux}", "{arch: x64}", true),
        ("[linux, x64]", "[linux]", true),
        ("[linux, x64]", "[linux, x64]", false),
        ("[linux, x64]", "[linux, arm64]", true),
        ("{true: x64, 1: linux}", "{'true': arm64}", false),
        ("{true: x64, 1: linux}", "{1: windows}", true),
        ("{1.0e+60: linux}", "{1.0e+60: windows}", false),
    ] {
        assert_eq!(
            static_axis_conflict(&parse(original), &parse(filter), &mut LookupBudget::with_limit(128)),
            Ok(conflicts),
            "{original} vs {filter}",
        );
    }
}

#[test]
fn structural_equality_requires_matching_mapping_fields_and_array_lengths() {
    let parse = |text| serde_yaml::from_str::<Value>(text).unwrap();
    let original = parse("{platform: [linux, x64], version: 1}");
    for (candidate, equal) in [
        ("{version: 1.0, platform: [linux, x64]}", true),
        ("{platform: [linux, arm64], version: 1}", false),
        ("{platform: [linux], version: 1}", false),
        ("{platform: [linux, x64], revision: 1}", false),
        ("{platform: [linux, x64]}", false),
    ] {
        assert_eq!(
            ComparisonBudget::default().same_value(Some(&&original), &parse(candidate)).unwrap(),
            equal,
            "{candidate}",
        );
    }
}

#[test]
fn dynamic_key_filter_still_rejects_missing_literal_keys_without_left_dynamism() {
    let parse = |text| serde_yaml::from_str::<Value>(text).unwrap();
    let gate: Arc<str> = Arc::from("gate");
    let filter = parse("{ mode: keep, required: skip, '${{ matrix.dyn }}': x }");
    let literal = parse("{ mode: keep }");
    let mut budget = ComparisonBudget::default();
    let row = Row::from([(Arc::clone(&gate), &literal)]);
    assert!(matches!(budget.entry(&row, &[(Arc::clone(&gate), &filter)], false), Ok(Match::No)));
    for uncertain_left in [
        "{ mode: keep, '<<': { required: other } }",
        "{ mode: keep, '${{ inputs.key }}': 1 }",
    ] {
        let left = parse(uncertain_left);
        let row = Row::from([(Arc::clone(&gate), &left)]);
        let mut budget = ComparisonBudget::default();
        assert!(
            matches!(
                budget.entry(&row, &[(Arc::clone(&gate), &filter)], false),
                Ok(Match::Uncertain("a dynamic matrix key"))
            ),
            "{uncertain_left}"
        );
    }
    let quoted_same = parse("{ 'true': skip, '${{ vars.FIELD }}': keep }");
    let quoted_diff = parse("{ 'true': other, '${{ vars.FIELD }}': keep }");
    let bool_row_val = parse("{ true: skip, mode: keep }");
    let bool_row = Row::from([(Arc::clone(&gate), &bool_row_val)]);
    assert!(matches!(
        ComparisonBudget::default().entry(&bool_row, &[(Arc::clone(&gate), &quoted_same)], false),
        Ok(Match::Uncertain("a dynamic matrix key"))
    ));
    assert!(matches!(
        ComparisonBudget::default().entry(&bool_row, &[(Arc::clone(&gate), &quoted_diff)], false),
        Ok(Match::No)
    ));
}

#[test]
fn quoted_scalar_keys_in_dynamic_exclusions_stay_uncertain_without_false_violation() {
    use crate::codebase::rules::github_actions_runner_policy::{
        diagnostics_with_files_and_sources, RULE_ID,
    };
    use crate::codebase::ts_source::{FileInventory, SourceStore};
    use std::sync::Arc;

    let root = crate::test_support::rule_fixture_root(RULE_ID).join("matrix-membership-review");
    let files = [root.join(".github/workflows/nested-exclude-quoted-keys.yml")];
    let sources = SourceStore::new(Arc::new(FileInventory::from_paths(&files)));
    for mode in ["advise", "ignore"] {
        let config = serde_yaml::from_str(&format!(
            "rules:\n  - rule: github-actions-runner-policy\n    scope: repository\n    options:\n      unanalyzable: {mode}\n      allowedLabels: [fleet-allowed]\n"
        ))
        .unwrap();
        let report =
            diagnostics_with_files_and_sources(&root, &config, &files, &sources, false).unwrap();
        assert!(report.findings.is_empty(), "{mode}: {:?}", report.findings);
        assert_eq!(report.advisories.len(), usize::from(mode == "advise"));
    }
}
