use std::path::PathBuf;

fn fixture() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/postgres-unanalyzable-error/fixture")
}

#[test]
fn postgres_static_schema_unanalyzable_error_is_fail_closed() {
    let root = fixture();
    let cases = [
        (
            "report",
            root.clone(),
            root.join("unanalyzable-static-report.yml"),
        ),
        (
            "advise",
            root.clone(),
            root.join("unanalyzable-static-advise.yml"),
        ),
        (
            "error",
            root.clone(),
            root.join("unanalyzable-static-error.yml"),
        ),
        (
            "ignore",
            root.clone(),
            root.join("unanalyzable-static-ignore.yml"),
        ),
        (
            "suppressed",
            root.clone(),
            root.join("unanalyzable-static-suppressed.yml"),
        ),
        (
            "unknown_report",
            root.clone(),
            root.join("unanalyzable-static-unknown-report.yml"),
        ),
        (
            "unknown_error",
            root.clone(),
            root.join("unanalyzable-static-unknown-error.yml"),
        ),
        (
            "out_of_scope_error",
            root.clone(),
            root.join("unanalyzable-static-out-of-scope-error.yml"),
        ),
        (
            "supplement_out_of_scope_error",
            root.clone(),
            root.join("unanalyzable-static-supplement-out-of-scope-error.yml"),
        ),
        (
            "view_report",
            root.clone(),
            root.join("unanalyzable-static-view-report.yml"),
        ),
        (
            "view_error",
            root.clone(),
            root.join("unanalyzable-static-view-error.yml"),
        ),
        (
            "unproven_view_error",
            root.clone(),
            root.join("unanalyzable-static-unproven-view-error.yml"),
        ),
        (
            "catalogued_unproven_view_error",
            root.clone(),
            root.join("unanalyzable-static-unproven-view-catalog-error.yml"),
        ),
        (
            "custom_message",
            root.clone(),
            root.join("unanalyzable-static-custom-message.yml"),
        ),
        (
            "both_error",
            root.clone(),
            root.join("unanalyzable-static-both-error.yml"),
        ),
        (
            "partial_category_gap_error",
            root.clone(),
            root.join("unanalyzable-static-partial-category-error.yml"),
        ),
        (
            "partial_category_gap_fk_error",
            root.clone(),
            root.join("unanalyzable-static-partial-category-fk-error.yml"),
        ),
    ];
    let reports = super::check_json_snapshot::assert_saved_fixture_report(
        "postgres_static_schema_unanalyzable_error",
        &cases,
        &[],
        &[],
    );
    let report_rules = reports["report"]["report"]["rules"].as_array().unwrap();
    assert!(report_rules.iter().any(|finding| {
        finding["rule"] == "postgres-column-naming" && finding["target"] == "unanalyzable"
    }));
    assert!(report_rules.iter().any(|finding| {
        finding["rule"] == "postgres-column-naming"
            && finding["target"] == "column:public.accounts.displayName"
    }));
    assert_eq!(
        reports["advise"]["report"]["rules"],
        reports["report"]["report"]["rules"]
    );

    let error = &reports["error"];
    assert_eq!(error["exitCode"], 1);
    assert!(error["report"]["rules"].as_array().unwrap().is_empty());
    assert!(error["report"]["incomplete"]
        .as_array()
        .unwrap()
        .iter()
        .any(|failure| failure["message"]
            .as_str()
            .unwrap()
            .contains("withholds static schema evidence")));

    let ignore = &reports["ignore"];
    assert!(ignore["report"]["rules"]
        .as_array()
        .unwrap()
        .iter()
        .all(|finding| finding["target"] != "unanalyzable"));
    assert!(reports["suppressed"]["report"]["rules"]
        .as_array()
        .unwrap()
        .iter()
        .all(|finding| finding["target"] != "unanalyzable"));

    let unknown_report_rules = reports["unknown_report"]["report"]["rules"]
        .as_array()
        .unwrap();
    assert!(unknown_report_rules.iter().any(|finding| {
        finding["target"] == "unanalyzable"
            && finding["message"]
                .as_str()
                .unwrap()
                .contains("DROP SEQUENCE CASCADE")
    }));
    assert!(unknown_report_rules
        .iter()
        .any(|finding| finding["target"] == "column:public.known_bad.badName"));
    let unknown_error = &reports["unknown_error"];
    assert!(unknown_error["report"]["rules"]
        .as_array()
        .unwrap()
        .is_empty());
    assert!(unknown_error["report"]["incomplete"]
        .as_array()
        .unwrap()
        .iter()
        .any(|failure| failure["message"]
            .as_str()
            .unwrap()
            .contains("DROP SEQUENCE CASCADE")));

    let out_of_scope = &reports["out_of_scope_error"];
    assert!(out_of_scope["report"].get("incomplete").is_none());
    assert!(out_of_scope["report"]["rules"]
        .as_array()
        .unwrap()
        .iter()
        .any(|finding| finding["target"] == "column:accounts.displayName"));
    let supplement_out_of_scope = &reports["supplement_out_of_scope_error"];
    assert!(supplement_out_of_scope["report"]
        .get("incomplete")
        .is_none());
    assert!(supplement_out_of_scope["report"]["rules"]
        .as_array()
        .unwrap()
        .iter()
        .any(|finding| finding["target"] == "column:accounts.displayName"));

    for name in ["view_report", "view_error"] {
        assert!(
            reports[name]["report"].get("incomplete").is_none(),
            "{name}"
        );
        assert!(
            reports[name]["report"]["rules"]
                .as_array()
                .unwrap()
                .iter()
                .all(|finding| finding["target"] != "unanalyzable"),
            "{name}"
        );
    }
    let unproven_view = &reports["unproven_view_error"];
    assert!(unproven_view["report"]["rules"]
        .as_array()
        .unwrap()
        .is_empty());
    assert!(unproven_view["report"]["incomplete"]
        .as_array()
        .unwrap()
        .iter()
        .any(|failure| failure["message"]
            .as_str()
            .unwrap()
            .contains("view output types require query analysis")));
    let catalogued_unproven_view = &reports["catalogued_unproven_view_error"];
    assert!(catalogued_unproven_view["report"]
        .get("incomplete")
        .is_none());
    assert!(catalogued_unproven_view["report"]["rules"]
        .as_array()
        .unwrap()
        .iter()
        .any(|finding| finding["target"] == "view:account_ids"));

    assert!(reports["custom_message"]["report"]["rules"]
        .as_array()
        .unwrap()
        .iter()
        .any(|finding| finding["target"] == "unanalyzable"
            && finding["message"] == "Custom schema gap message."));

    let both = &reports["both_error"];
    assert!(both["report"]["incomplete"]
        .as_array()
        .unwrap()
        .iter()
        .any(|failure| failure["message"]
            .as_str()
            .unwrap()
            .contains("withholds static schema evidence")));
    assert!(both["report"]["rules"]
        .as_array()
        .unwrap()
        .iter()
        .any(|finding| finding["message"]
            .as_str()
            .unwrap()
            .starts_with("[database] ")
            && finding["target"] == "column:accounts.displayName"));

    let partial_category = &reports["partial_category_gap_error"];
    assert!(partial_category["report"].get("incomplete").is_none());
    let partial_rules = partial_category["report"]["rules"].as_array().unwrap();
    assert!(partial_rules
        .iter()
        .any(|finding| finding["target"] == "column:accounts.displayName"));
    assert!(partial_rules
        .iter()
        .all(|finding| finding["target"] != "unanalyzable"));
    assert!(partial_category["report"]["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .all(|warning| !warning
            .as_str()
            .unwrap()
            .contains("some PostgreSQL column inventories are unavailable")));

    let partial_category_fk = &reports["partial_category_gap_fk_error"];
    assert!(partial_category_fk["report"].get("incomplete").is_none());
    let partial_fk_rules = partial_category_fk["report"]["rules"].as_array().unwrap();
    assert!(partial_fk_rules
        .iter()
        .any(|finding| finding["target"] == "column:accounts.displayName"));
    assert!(partial_fk_rules
        .iter()
        .all(|finding| finding["target"] != "unanalyzable"));
    assert!(partial_category_fk["report"]["warnings"]
        .as_array()
        .unwrap()
        .is_empty());
}
