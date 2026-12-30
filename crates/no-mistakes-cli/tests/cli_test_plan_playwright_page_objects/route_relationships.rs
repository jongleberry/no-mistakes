#[test]
fn route_and_test_relationships_skip_specs_without_goto_path() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/playwright-page-objects-no-goto");
    for relationship in ["route", "test"] {
        let output = run(&[
            "dependents",
            "--root",
            root.to_str().unwrap(),
            "--relationship",
            relationship,
            "--verbose-timings",
            "--format",
            "json",
            "app/settings/page.tsx",
        ]);
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(output.status.success(), "{relationship}: {stderr}");
        let report: Value = serde_json::from_str(&stdout(&output)).unwrap();
        let files: Vec<_> = report["files"]
            .as_array()
            .unwrap()
            .iter()
            .map(|entry| entry["path"].as_str().unwrap())
            .collect();
        assert!(
            files.contains(&"e2e/settings.spec.ts"),
            "{relationship}: {files:?}"
        );
        assert!(
            !files.contains(&"e2e/no-goto.spec.ts"),
            "{relationship}: {files:?}"
        );
        assert!(
            stderr.contains("[work] playwright.navigation_evaluated_specs: 1"),
            "{relationship}: {stderr}"
        );
        assert!(
            !stderr.contains("[timing] playwright.navigation_lower:"),
            "{relationship}: {stderr}"
        );
    }
}

#[test]
fn fallthrough_uses_the_navigation_default() {
    let plan = plan_for(
        "playwright-fallthrough",
        ".no-mistakes.yml",
        "app/b/page.tsx",
    );
    assert_eq!(selected(&plan), ["e2e/default.spec.ts"], "{plan}");
}

#[test]
fn unknown_conditional_storage_path_warns() {
    let plan = plan_for("playwright-fallthrough", "dynamic.yml", "app/b/page.tsx");
    assert!(
        plan["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|warning| warning["message"]
                .as_str()
                .unwrap()
                .contains("storageState")),
        "{plan}"
    );
}
