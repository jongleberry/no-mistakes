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
        (
            "vitest",
            "go/money/money.go",
            vec!["go/routes/latin1.go", "python/workers/latin1_worker.py"],
        ),
        (
            "playwright",
            "go/money/money.go",
            vec!["go/routes/latin1.go", "python/workers/latin1_worker.py"],
        ),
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

    let relay_root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/plan-unread-backend-relay/fixture");
    let relay_clean_root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/plan-unread-backend-relay-clean/fixture");
    for (dir, changed, expected_selected, expected_unread) in [
        (
            &relay_root,
            "go/ledger/ledger.go",
            vec![],
            vec!["rust/src/gateway.rs"],
        ),
        (&relay_root, "go/util/local.go", vec![], vec![]),
        (
            &relay_root,
            "web/other.ts",
            vec!["web/other.test.ts"],
            vec![],
        ),
        (
            &relay_clean_root,
            "go/ledger/ledger.go",
            vec!["web/gateway.test.ts"],
            vec![],
        ),
    ] {
        let output = tests_plan_json_impl(crate::options::test_json_arg(
            json!({
                "root": dir,
                "framework": "vitest",
                "changedFiles": [changed]
            })
            .to_string(),
        ))
        .unwrap();
        let plan: serde_json::Value = serde_json::from_str(&output).unwrap();
        let selected: Vec<&str> = plan["selected_tests"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| t["test_file"].as_str().unwrap())
            .collect();
        assert_eq!(selected, expected_selected, "{dir:?} {changed}: {plan}");
        assert_eq!(
            unreadable(&plan),
            expected_unread,
            "{dir:?} {changed}: {plan}"
        );
    }
}
