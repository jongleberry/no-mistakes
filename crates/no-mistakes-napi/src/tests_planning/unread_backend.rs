#[test]
fn tests_plan_json_warns_on_unreadable_backend_source() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/plan-unread-backend/fixture");
    let unreadable = |plan: &serde_json::Value| -> Vec<String> {
        plan["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|w| w["type"] == "unreadable-source")
            .map(|w| w["file"].as_str().unwrap().to_string())
            .collect()
    };

    for (framework, changed, expected) in [
        ("vitest", "go/money/money.go", vec!["go/routes/latin1.go"]),
        ("playwright", "go/money/money.go", vec!["go/routes/latin1.go"]),
        ("vitest", "web/button.ts", vec![]),
        ("playwright", "web/button.ts", vec![]),
    ] {
        let output = tests_plan_json_impl(crate::options::test_json_arg(
            json!({
                "root": root,
                "framework": framework,
                "changedFiles": [changed]
            })
            .to_string(),
        ))
        .unwrap();
        let plan: serde_json::Value = serde_json::from_str(&output).unwrap();
        assert_eq!(unreadable(&plan), expected, "{framework} {changed}: {plan}");
    }
}
