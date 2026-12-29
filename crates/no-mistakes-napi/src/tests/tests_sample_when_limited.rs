use serde_json::json;

#[test]
fn tests_plan_json_samples_limited_group_from_config() {
    let root = super::fixture_root("test-plan-sample-when-limited");
    let options = json!({
        "framework": "vitest",
        "root": root,
        "changedFiles": ["changed.test.mts"],
        "environment": "sampledSnake"
    })
    .to_string();
    let output = crate::tests_plan_json_impl(crate::options::test_json_arg(options)).unwrap();
    let plan: serde_json::Value = serde_json::from_str(&output).unwrap();

    assert_eq!(plan["fallback_triggered"], false);
    assert_eq!(plan["selected_tests"].as_array().unwrap().len(), 2);
    assert_eq!(plan["groups"][1]["truncated"], true);
    assert_eq!(plan["groups"][1]["selected_count"], 1);
    assert_eq!(plan["groups"][1]["candidate_count"], 4);
    assert_eq!(plan["groups"][1]["selected"][0], "zeta.test.mts");
}

#[test]
fn tests_plan_json_accounts_for_selected_tests_and_reports_unmatched_changes() {
    let options = json!({
        "framework": "vitest",
        "root": super::fixture_root("test-plan-sample-when-limited"),
        "changedFiles": ["changed.test.mts", "deleted.asset", "deleted.asset"],
        "environment": "sampledSnake"
    });
    let output =
        crate::tests_plan_json_impl(crate::options::test_json_arg(options.to_string())).unwrap();
    let plan: serde_json::Value = serde_json::from_str(&output).unwrap();
    assert_eq!(plan["unaccounted_changed_files"], json!(["deleted.asset"]));
    assert_eq!(plan["fallback_triggered"], false);
}

#[test]
fn tests_plan_native_support_keeps_direct_helpers_and_recognizes_test_declarations() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/native-support");
    for (framework, files, support) in [
        (
            "dotnet",
            vec![
                "checks/Legacy.cs",
                "checks/Modern.cs",
                "checks/Sample.cs",
                "checks/MockTests.cs",
            ],
            "checks/MockTests.cs",
        ),
        (
            "swift",
            vec!["clock/Tests/QuartzChecks/MockTests.swift"],
            "clock/Tests/QuartzChecks/MockTests.swift",
        ),
    ] {
        let options = json!({"fullSuiteThreshold": "off", "root": root, "framework": framework, "changedFiles": files});
        let output =
            crate::tests_plan_json_impl(crate::options::test_json_arg(options.to_string()))
                .unwrap();
        let plan: serde_json::Value = serde_json::from_str(&output).unwrap();
        let selected = plan["selected_tests"].as_array().unwrap();
        for file in files {
            let test = selected
                .iter()
                .find(|item| item["test_file"] == file)
                .unwrap();
            if file == support {
                assert_eq!(test["kind"], "support");
            } else {
                assert!(test.get("kind").is_none(), "{test}");
            }
        }
    }
}
