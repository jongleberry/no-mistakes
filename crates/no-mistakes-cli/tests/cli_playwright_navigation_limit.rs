use super::report_for;

#[test]
fn declared_optional_field_limit_keeps_only_the_affected_spec_for_other_routes() {
    let fixture = "../playwright/optional-field";
    let page = "app/server/page.tsx";
    let plan = report_for(
        fixture,
        &[
            "tests",
            "plan",
            "playwright",
            "--changed-file",
            page,
            "--format",
            "json",
        ],
    );
    let tests = plan["selected_tests"].as_array().unwrap();
    assert!(
        tests
            .iter()
            .any(|test| test["test_file"] == "limit.spec.ts"),
        "{plan}"
    );
    assert!(!tests
        .iter()
        .any(|test| test["test_file"] == "recall/constructor.spec.ts"));
    assert!(
        plan["warnings"].as_array().unwrap().iter().any(|warning| {
            warning["type"] == "playwright-navigation-unresolved"
                && warning["file"] == "limit.spec.ts"
                && warning["message"].as_str().unwrap().contains("limit")
        }),
        "{plan}"
    );

    let report = report_for(fixture, &["dependents", page, "--format", "json"]);
    assert!(
        report["diagnostics"]
            .as_array()
            .unwrap()
            .iter()
            .any(|warning| {
                warning["kind"] == "playwright-navigation-limit"
                    && warning["file"] == "limit.spec.ts"
            }),
        "{report}"
    );
    assert!(!report["files"]
        .as_array()
        .unwrap()
        .iter()
        .any(|entry| entry["path"] == "limit.spec.ts"));
}
