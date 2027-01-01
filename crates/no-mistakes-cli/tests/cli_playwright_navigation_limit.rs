// no-mistakes-disable-file test-correspondence: report_for runs the compiled CLI against a saved fixture.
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
    assert_eq!(tests.len(), 1, "{plan}");
    assert_eq!(tests[0]["test_file"], "limit.spec.ts");
    assert_eq!(tests[0]["reasons"], serde_json::json!([]));
    assert_eq!(plan["unaccounted_changed_files"], serde_json::json!([page]));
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
    assert!(
        !report["files"]
            .as_array()
            .unwrap()
            .iter()
            .any(|entry| entry["path"] == "limit.spec.ts")
    );
}

#[test]
fn navigation_limit_preserves_unaccounted_fallback() {
    let page = "app/server/page.tsx";
    let plan = report_for(
        "../playwright/optional-field",
        &[
            "tests",
            "plan",
            "playwright",
            "--changed-file",
            page,
            "--environment",
            "ci",
            "--format",
            "json",
        ],
    );
    assert_eq!(plan["unaccounted_changed_files"], serde_json::json!([page]));
    assert_eq!(plan["fallback_triggered"], true, "{plan}");
    assert_eq!(
        plan["selected_tests"].as_array().unwrap().len(),
        9,
        "{plan}"
    );
}

#[test]
fn navigation_limit_dependencies_follow_reached_specs_before_filters() {
    for (root, options, expected) in [
        ("limit.spec.ts", &[][..], true),
        ("entry.ts", &["--filter", "app/**"], true),
        ("recall/assign.spec.ts", &[], false),
        ("limit.spec.ts", &["--relationship", "import"], false),
    ] {
        let mut args = vec!["dependencies", root, "--format", "json"];
        args.extend_from_slice(options);
        let report = report_for("../playwright/optional-field", &args);
        let warned = report["diagnostics"]
            .as_array()
            .unwrap()
            .iter()
            .any(|warning| {
                warning["kind"] == "playwright-navigation-limit"
                    && warning["file"] == "limit.spec.ts"
            });
        assert_eq!(warned, expected, "{args:?}: {report}");
    }
}
