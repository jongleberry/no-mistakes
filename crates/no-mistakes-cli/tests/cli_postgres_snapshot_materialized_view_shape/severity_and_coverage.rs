#[test]
fn materialized_view_index_and_identity_edges_keep_valid_controls_clear() {
    let checked = report("edges", "edges.yml");
    let expected: BTreeSet<_> = [
        "bad_nonkey_function_equality",
        "bad_distinct_subquery",
        "bad_named_window_subquery",
        "bad_renamed_table_columns",
        "bad_from_function_subquery",
        "bad_lateral_function_subquery",
        "bad_unnest_subquery",
        "bad_in_list",
        "bad_function_range_nonkey",
        "bad_function_between_nonkey",
        "bad_function_wrapped_range_nonkey",
        "bad_nested_outer_on",
        "bad_bare_ambiguous_range",
        "bad_bare_unknown_peer",
        "bad_or_different_aliases",
        "bad_nested_full_on",
        "bad_table_arm",
        "bad_query_kind",
        "bad_multiple_statements",
        "bad_union_table_arm",
        "bad_cte_table_arm",
        "bad_empty_unique",
        "bad_deferred_unique",
        "bad_invalid_read",
        "bad_not_ready_read",
        "bad_partial_base_index",
        "bad_nonleading_base_index",
        "bad_recursive",
        "bad_quoted_wrong_case",
        "bad_quoted_function_identity",
        "bad_quoted_function_case",
        "bad_foreign_schema",
        "bad_or_unindexed_column",
    ]
    .into_iter()
    .map(|name| format!("materialized-view:{name}"))
    .collect();
    let actual: BTreeSet<_> = targets(&checked).into_iter().map(str::to_owned).collect();
    assert_eq!(actual, expected, "{checked}");
}

#[test]
fn materialized_view_default_severity_fails_unless_shared_severity_is_advisory() {
    let output = run("fail", "default.yml");
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    let explicit = run("fail", "error.yml");
    assert_eq!(explicit.status.code(), Some(1), "{explicit:?}");
    assert_eq!(output.stdout, explicit.stdout);
    let checked: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert!(
        checked["advisories"].as_array().unwrap().is_empty(),
        "{checked}"
    );
    assert!(
        checked["rules"].as_array().unwrap().iter().any(|finding| {
            finding["rule"] == RULE && finding["target"] == "materialized-view:bad_unbounded"
        }),
        "{checked}"
    );
    let advisory = report("fail", "advisory.yml");
    assert!(
        advisory["rules"].as_array().unwrap().is_empty(),
        "{advisory}"
    );
    assert!(targets(&advisory).contains("materialized-view:bad_unbounded"));
}

#[test]
fn materialized_view_shape_requires_complete_catalog_evidence() {
    let output = run("ordering", "default.yml");
    assert!(!output.status.success(), "{output:?}");
    let checked: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert!(checked["incomplete"]
        .as_array()
        .unwrap()
        .iter()
        .any(|entry| {
            entry["message"]
                .as_str()
                .unwrap()
                .contains("complete schema catalog")
        }));
}

#[test]
fn materialized_view_mixed_applications_follow_shared_rule_severity() {
    let output = run("mixed", "mixed.yml");
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    let checked: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert!(targets(&checked).is_empty(), "{checked}");
    let errors = checked["rules"].as_array().unwrap();
    let error_targets: BTreeSet<_> = errors
        .iter()
        .filter_map(|finding| finding["target"].as_str())
        .collect();
    assert_eq!(
        error_targets,
        BTreeSet::from([
            "materialized-view:bad_advised",
            "materialized-view:bad_reported",
        ])
    );
    assert!(errors
        .iter()
        .filter(|finding| finding["target"] == "materialized-view:bad_advised")
        .all(|finding| finding["message"]
            .as_str()
            .unwrap()
            .starts_with("Review the advised view")));
    let excluded = run("mixed", "excluded-error.yml");
    assert_eq!(excluded.status.code(), Some(1), "{excluded:?}");
    let checked: Value = serde_json::from_slice(&excluded.stdout).unwrap();
    assert!(targets(&checked).is_empty(), "{checked}");
    let error_targets: BTreeSet<_> = checked["rules"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|finding| finding["target"].as_str())
        .collect();
    assert_eq!(
        error_targets,
        BTreeSet::from(["materialized-view:bad_advised"])
    );
}
