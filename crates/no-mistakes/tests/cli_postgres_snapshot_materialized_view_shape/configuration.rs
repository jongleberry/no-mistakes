#[test]
fn materialized_view_controls_cover_indexes_and_every_base_read() {
    let checked = report("fail", "advisory.yml");
    assert_eq!(checked["rules"], serde_json::json!([]), "{checked}");
    assert_eq!(checked["warnings"], serde_json::json!([]), "{checked}");
    let expected: BTreeSet<_> = [
        "bad_nested_view",
        "bad_no_indexes",
        "bad_no_unique",
        "bad_only_unique",
        "bad_partial_unique",
        "bad_expression_unique",
        "bad_invalid_unique",
        "bad_not_ready",
        "bad_not_live",
        "bad_unbounded",
        "bad_equality",
        "bad_unindexed",
        "bad_or",
        "bad_left_join",
        "bad_cte",
        "bad_scalar_subquery",
        "bad_limit",
        "bad_unknown",
        "bad_parse",
    ]
    .into_iter()
    .map(|name| format!("materialized-view:{name}"))
    .collect();
    let actual: BTreeSet<_> = targets(&checked).into_iter().map(str::to_owned).collect();
    assert_eq!(actual, expected, "{checked}");
    assert!(checked["advisories"]
        .as_array()
        .unwrap()
        .iter()
        .all(|finding| { finding["rule"] == RULE && finding["file"] == "schema.json" }));
    let compliant = report("pass", "pass.yml");
    assert!(targets(&compliant).is_empty(), "{compliant}");
}

#[test]
fn materialized_view_configuration_changes_only_selected_requirements() {
    let zero = report("fail", "zero-additional.yml");
    let zero_targets = targets(&zero);
    assert!(!zero_targets.contains("materialized-view:bad_only_unique"));
    assert!(zero_targets.contains("materialized-view:bad_no_unique"));
    assert!(zero_targets.contains("materialized-view:bad_unbounded"));

    let two = report("fail", "two-additional.yml");
    let two_targets = targets(&two);
    assert!(two_targets.contains("materialized-view:good_range"));
    assert!(!two_targets.contains("materialized-view:good_extra_two"));
    assert!(two_targets.contains("materialized-view:bad_unbounded"));

    let no_window = report("fail", "no-window-functions.yml");
    assert!(targets(&no_window).contains("materialized-view:good_window"));
    assert!(!targets(&no_window).contains("materialized-view:good_time"));
    assert!(targets(&no_window).contains("materialized-view:bad_unbounded"));

    let no_allow = report("fail", "no-base-allow.yml");
    assert!(targets(&no_allow).contains("materialized-view:good_allowed"));
    assert!(targets(&no_allow).contains("materialized-view:bad_unbounded"));

    let allowed = report("fail", "allow.yml");
    assert!(!targets(&allowed).contains("materialized-view:bad_unbounded"));
    assert!(targets(&allowed).contains("materialized-view:bad_left_join"));
}

#[test]
fn materialized_view_rule_off_and_suppression_preserve_empty_reports() {
    let off = run("fail", "off.yml");
    let empty = run("fail", "empty.yml");
    assert!(off.status.success(), "{off:?}");
    assert!(empty.status.success(), "{empty:?}");
    assert_eq!(off.stdout, empty.stdout);
    let suppressed = report("suppressed", "suppressed.yml");
    assert!(targets(&suppressed).is_empty(), "{suppressed}");
}

#[test]
fn materialized_view_invalid_options_fail_with_actionable_errors() {
    for (options, field) in [
        ("invalid-reason.yml", "reason"),
        ("invalid-min.yml", "minAdditionalIndexes"),
        ("invalid-window-name.yml", "windowFunctions"),
        ("invalid-window-target.yml", "windowFunctions"),
        ("duplicate-base-allow.yml", "allowBaseTables"),
        ("empty-base-table.yml", "allowBaseTables"),
    ] {
        let output = run("fail", options);
        assert!(!output.status.success(), "{options}: {output:?}");
        let text = format!(
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(text.contains(RULE), "{options}: {text}");
        assert!(text.contains(field), "{options}: {text}");
    }
}
