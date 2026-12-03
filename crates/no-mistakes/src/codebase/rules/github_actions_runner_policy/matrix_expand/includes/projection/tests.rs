use super::super::matrix_entry_pairs;
use super::*;
use crate::codebase::rules::github_actions_runner_policy::RULE_ID;

#[test]
fn final_include_only_reuses_complete_static_projections_within_budget() {
    let root = crate::test_support::rule_fixture_root(RULE_ID);
    let source = std::fs::read_to_string(root.join("matrix/include-projection.yml")).unwrap();
    let cases: Value = serde_yaml::from_str(&source).unwrap();
    let path: &[&str] = &["target", "runner"];
    let relevant = &[path];
    for name in [
        "missing-property",
        "dynamic-label",
        "dynamic-parent",
        "non-scalar-label",
    ] {
        let pairs = matrix_entry_pairs(&cases[name], "include", &mut RowBudget(1024)).unwrap();
        assert!(
            complete_projection(
                &pairs,
                relevant,
                &mut LookupBudget::with_limit(1024),
                &mut RowBudget(1024)
            )
            .unwrap()
            .is_none(),
            "{name}",
        );
    }
    let pairs = matrix_entry_pairs(&cases["known"], "include", &mut RowBudget(1024)).unwrap();
    for limit in [0, 7, 8, 15] {
        let error = complete_projection(
            &pairs,
            relevant,
            &mut LookupBudget::with_limit(limit),
            &mut RowBudget(1024),
        )
        .unwrap_err();
        assert!(
            error.contains("property lookup work limit"),
            "{limit}: {error}"
        );
    }
    let error = complete_projection(
        &pairs,
        relevant,
        &mut LookupBudget::with_limit(1024),
        &mut RowBudget(0),
    )
    .unwrap_err();
    assert!(error.contains("row byte budget"));
    let row = complete_projection(
        &pairs,
        relevant,
        &mut LookupBudget::with_limit(1024),
        &mut RowBudget(1024),
    )
    .unwrap()
    .unwrap();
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
        assert_eq!(
            last_referenced_overlay(items, &[path], &mut LookupBudget::with_limit(1024)).unwrap(),
            expected,
            "{name}"
        );
    }
    let items = cases["metadata-later"].as_sequence().unwrap();
    assert!(last_referenced_overlay(items, &[path], &mut LookupBudget::with_limit(0)).is_err());
}

#[test]
fn projection_classifies_unknown_shape_lookup_changes_and_budget_edges() {
    let parse = |yaml: &str| serde_yaml::from_str::<Value>(yaml).unwrap();
    let mut lookups = LookupBudget::with_limit(1024);
    assert_eq!(
        last_referenced_overlay(&[], &[], &mut lookups).unwrap(),
        None
    );
    assert_eq!(
        last_referenced_overlay(&[Value::from("not a map")], &[&["runner"]], &mut lookups).unwrap(),
        Some(0)
    );
    let mut non_string_key = serde_yaml::Mapping::new();
    non_string_key.insert(Value::Null, Value::from("value"));
    assert_eq!(
        last_referenced_overlay(
            &[Value::Mapping(non_string_key)],
            &[&["runner"]],
            &mut lookups
        )
        .unwrap(),
        Some(0)
    );
    assert_eq!(
        last_referenced_overlay(
            &[parse("'${{ inputs.key }}': value")],
            &[&["runner"]],
            &mut lookups
        )
        .unwrap(),
        Some(0)
    );
    assert!(
        last_referenced_overlay(
            &[parse("runner: fleet")],
            &[&["runner"]],
            &mut LookupBudget::with_limit(0)
        )
        .is_err()
    );

    let before = parse("[fleet]");
    let same = parse("[fleet]");
    let changed = parse("[other]");
    let mut comparisons = ComparisonBudget::default();
    assert!(
        !changes_referenced_path(
            "runner",
            Some(&before),
            &same,
            &[],
            &mut lookups,
            &mut comparisons
        )
        .unwrap()
    );
    assert!(
        changes_referenced_path(
            "runner",
            Some(&before),
            &changed,
            &[],
            &mut lookups,
            &mut comparisons
        )
        .unwrap()
    );
    let nested = &[&["runner"][..]];
    assert!(
        !changes_referenced_path(
            "runner",
            Some(&before),
            &same,
            nested,
            &mut lookups,
            &mut comparisons
        )
        .unwrap()
    );
    let dynamic_parent = parse("'${{ inputs.target }}'");
    assert!(
        changes_referenced_path(
            "runner",
            None,
            &dynamic_parent,
            &[&["runner", "nested"]],
            &mut lookups,
            &mut comparisons
        )
        .unwrap()
    );
    assert!(
        changes_referenced_path(
            "runner",
            None,
            &changed,
            nested,
            &mut lookups,
            &mut comparisons
        )
        .unwrap()
    );
    assert!(
        !changes_referenced_path(
            "unrelated",
            Some(&before),
            &changed,
            nested,
            &mut lookups,
            &mut comparisons
        )
        .unwrap()
    );
    let dynamic = parse("'${{ inputs.runner }}'");
    assert!(
        changes_referenced_path(
            "runner",
            None,
            &dynamic,
            nested,
            &mut LookupBudget::with_limit(0),
            &mut comparisons
        )
        .unwrap_err()
        .contains("property lookup work limit")
    );
    assert!(
        changes_referenced_path(
            "runner",
            None,
            &dynamic,
            nested,
            &mut lookups,
            &mut comparisons
        )
        .unwrap()
    );
    assert!(
        changes_referenced_path(
            "runner",
            None,
            &parse("{nested: value}"),
            nested,
            &mut lookups,
            &mut comparisons
        )
        .unwrap()
    );

    let projected_value = parse("target: {runner: fleet}");
    let projected = matrix_entry_pairs(&projected_value, "include", &mut RowBudget(1024)).unwrap();
    assert!(
        complete_projection(&projected, &[&[]], &mut lookups, &mut RowBudget(1024))
            .unwrap()
            .is_none()
    );
    assert!(
        complete_projection(
            &projected,
            &[&["missing", "runner"]],
            &mut lookups,
            &mut RowBudget(1024)
        )
        .unwrap()
        .is_none()
    );
    assert!(
        complete_projection(
            &projected,
            &[&["target", "missing"]],
            &mut lookups,
            &mut RowBudget(1024)
        )
        .unwrap()
        .is_none()
    );
    assert!(
        complete_projection(
            &projected,
            &[&["target", "runner"]],
            &mut LookupBudget::with_limit(0),
            &mut RowBudget(1024)
        )
        .is_err()
    );
}
