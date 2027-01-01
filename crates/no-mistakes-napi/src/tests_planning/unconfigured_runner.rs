#[test]
fn tests_plan_napi_reports_unconfigured_runner_warning() {
    let root = fixture_root("jest-test-plan");
    let output = tests_plan_json_impl(crate::options::test_json_arg(
        json!({
            "framework": "jest",
            "root": root,
            "config": "vitest-only.no-mistakes.yml",
            "changedFiles": ["src/value.ts"],
        })
        .to_string(),
    ))
    .unwrap();
    let plan: serde_json::Value = serde_json::from_str(&output).unwrap();

    assert_eq!(plan["selected_tests"], json!([]), "{plan:#}");
    let warnings = plan["warnings"].as_array().unwrap();
    assert_eq!(warnings.len(), 1, "{plan:#}");
    assert_eq!(warnings[0]["type"], "unconfigured-test-runner");
    assert_eq!(warnings[0]["file"], "tests.jest");
    let message = warnings[0]["message"].as_str().unwrap();
    assert!(message.contains("`jest`"), "{message}");
    assert!(message.contains("`vitest`"), "{message}");
}
