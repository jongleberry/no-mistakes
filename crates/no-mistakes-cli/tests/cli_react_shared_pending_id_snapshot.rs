use super::check_json_snapshot::{assert_saved_fixture_report, rules_path};

const RULE: &str = "react-no-shared-pending-id";

#[test]
fn check_json_snapshot_shared_pending_id() {
    let reports = assert_saved_fixture_report(
        "react_no_shared_pending_id",
        &[
            (
                "configured",
                rules_path(RULE, "fixture", "."),
                rules_path(RULE, "configs", "check.yml"),
            ),
            (
                "unanalyzable_report",
                rules_path(RULE, "fixture", "."),
                rules_path(RULE, "configs", "unanalyzable-report.yml"),
            ),
            (
                "unanalyzable_ignore",
                rules_path(RULE, "fixture", "."),
                rules_path(RULE, "configs", "unanalyzable-ignore.yml"),
            ),
            (
                "parse_error",
                rules_path(RULE, "parse-error", "."),
                rules_path(RULE, "configs", "parse-error.yml"),
            ),
            (
                "default_off",
                rules_path(RULE, "fixture", "."),
                rules_path(RULE, "configs", "default-off.yml"),
            ),
        ],
        &[],
        &[],
    );
    let configured = &reports["configured"];
    assert_eq!(configured["exitCode"], 1);
    let findings = configured["report"]["rules"].as_array().unwrap();
    assert_eq!(findings.len(), 5);
    assert!(findings.iter().all(|finding| finding["rule"] == RULE));
    assert_eq!(
        configured["report"]["advisories"].as_array().unwrap().len(),
        1
    );
    assert_eq!(
        reports["unanalyzable_report"]["report"]["rules"]
            .as_array()
            .unwrap()
            .len(),
        6
    );
    assert_eq!(
        reports["unanalyzable_report"]["report"]["advisories"],
        serde_json::json!([])
    );
    assert_eq!(
        reports["unanalyzable_ignore"]["report"]["rules"]
            .as_array()
            .unwrap()
            .len(),
        5
    );
    assert_eq!(
        reports["unanalyzable_ignore"]["report"]["advisories"],
        serde_json::json!([])
    );
    assert_eq!(
        reports["parse_error"]["report"]["advisories"],
        serde_json::json!([])
    );
    assert_eq!(reports["default_off"]["exitCode"], 0);
    assert_eq!(
        reports["default_off"]["report"]["rules"],
        serde_json::json!([])
    );
    assert_eq!(
        reports["default_off"]["report"]["advisories"],
        serde_json::json!([])
    );
}

#[test]
fn check_json_snapshot_pending_delegation() {
    let reports = assert_saved_fixture_report(
        "react_pending_delegation",
        &[(
            "delegation",
            rules_path(RULE, "delegation", "."),
            rules_path(RULE, "configs", "check.yml"),
        )],
        &[],
        &[],
    );
    let report = &reports["delegation"]["report"];
    assert_eq!(report["rules"].as_array().unwrap().len(), 18);
    assert_eq!(report["advisories"].as_array().unwrap().len(), 12);
}

#[test]
fn check_json_snapshot_pending_bindings_regression() {
    let reports = assert_saved_fixture_report(
        "react_pending_bindings_regression",
        &[(
            "bindings",
            rules_path(RULE, "bindings-regression", "."),
            rules_path(RULE, "configs", "check.yml"),
        )],
        &[],
        &[],
    );
    let report = &reports["bindings"]["report"];
    assert_eq!(report["rules"].as_array().unwrap().len(), 6);
    assert_eq!(report["advisories"].as_array().unwrap().len(), 2);
}
