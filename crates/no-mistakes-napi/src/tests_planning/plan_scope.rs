#[test]
fn tests_plan_json_bounds_inventory_by_project_scope_and_preserves_in_scope_parity() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/plan-scope-inventory");

    let baseline_output = tests_plan_json_impl(crate::options::test_json_arg(
        json!({
            "framework": "vitest",
            "root": root,
            "changedFiles": ["app/src/core/calc.ts"]
        })
        .to_string(),
    ))
    .unwrap();
    let baseline: serde_json::Value = serde_json::from_str(&baseline_output).unwrap();

    assert_eq!(baseline["inventory"]["scope"], "projects", "{baseline:#}");
    assert!(baseline["inventory"]["skipped_files"].as_u64().unwrap() >= 3);
    assert_eq!(baseline["inventory"]["sources"]["imports"], 1, "{baseline:#}");
    assert_eq!(
        baseline["selected_tests"]
            .as_array()
            .unwrap()
            .iter()
            .map(|test| test["test_file"].as_str().unwrap())
            .collect::<Vec<_>>(),
        ["app/src/core/calc.test.ts"]
    );

    let narrowed_output = tests_plan_json_impl(crate::options::test_json_arg(
        json!({
            "framework": "vitest",
            "root": root,
            "config": ".no-mistakes.narrowed.yml",
            "changedFiles": ["app/src/core/calc.ts"]
        })
        .to_string(),
    ))
    .unwrap();
    let narrowed: serde_json::Value = serde_json::from_str(&narrowed_output).unwrap();

    assert!(
        narrowed["inventory"]["total_files"].as_u64().unwrap()
            < baseline["inventory"]["total_files"].as_u64().unwrap(),
        "narrowed inventory must shrink vs baseline: {narrowed:#} vs {baseline:#}"
    );
    assert!(
        narrowed["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|warning| {
                warning["type"] == "project-include-empty"
                    && warning["message"].as_str().unwrap_or("").contains("api")
            }),
        "{narrowed:#}"
    );
    assert_eq!(narrowed["selected_tests"], baseline["selected_tests"]);
    assert_eq!(narrowed["groups"], baseline["groups"]);
    assert_eq!(
        narrowed["execution_targets"],
        baseline["execution_targets"]
    );
    assert_eq!(
        narrowed["fallback_triggered"],
        baseline["fallback_triggered"]
    );
}
