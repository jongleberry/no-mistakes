use std::path::PathBuf;

fn fixture() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/postgres-catalog-supplement/fixture")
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
}
