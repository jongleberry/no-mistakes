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
