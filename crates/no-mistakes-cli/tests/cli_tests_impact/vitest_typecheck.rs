use super::*;

#[test]
fn vitest_typecheck_plans_importers_when_enabled() {
    for (fixture, changed, expected) in [
        (
            "vitest-typecheck",
            "src/index.ts",
            &["tests/count.test-d.ts"][..],
        ),
        (
            "vitest-type-default",
            "src/fern.ts",
            &["src/a.test-d.ts", "src/b.spec-d.mts"],
        ),
        ("vitest-empty-suite", "src/fern.ts", &["src/leaf.unit.ts"]),
        ("vitest-nested", "src/fern.ts", &["src/leaf.unit.ts"]),
    ] {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/test-plan")
            .join(fixture);
        let output = run(&[
            "tests",
            "plan",
            "vitest",
            "--root",
            root.to_str().unwrap(),
            "--changed-file",
            changed,
            "--full-suite-threshold=off",
            "--format",
            "json",
        ]);
        assert!(output.status.success(), "{output:?}");
        let plan: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
        assert_eq!(plan["fallback_triggered"], false, "{plan:#}");
        let files = plan["selected_tests"]
            .as_array()
            .unwrap()
            .iter()
            .map(|entry| entry["test_file"].as_str().unwrap())
            .collect::<Vec<_>>();
        assert_eq!(files, expected, "{fixture}: {plan:#}");
    }
}

#[test]
fn vitest_typecheck_targets_keep_project_and_independent_exclusions() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/vitest-typecheck-projects");
    let output = run(&[
        "tests",
        "targets",
        "vitest",
        "pkg/count.types.ts",
        "pkg/skip.types.ts",
        "pkg/other.test-d.ts",
        "outside.types.ts",
        "pkg/skip.test.ts",
        "--root",
        root.to_str().unwrap(),
        "--format",
        "json",
    ]);
    assert!(output.status.success(), "{output:?}");
    let report: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    let tests = report["tests"].as_array().unwrap();
    assert_eq!(tests.len(), 2, "{report:#}");
    for (test, file) in tests.iter().zip(["pkg/count.types.ts", "pkg/skip.test.ts"]) {
        assert_eq!(test["testFile"], file);
        assert_eq!(test["targets"].as_array().unwrap().len(), 1);
        assert_eq!(test["targets"][0]["project"], "contracts");
    }
}
