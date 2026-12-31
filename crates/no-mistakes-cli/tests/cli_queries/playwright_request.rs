#[test]
fn playwright_requests_select_tests_without_crossing_an_import_boundary() {
    let root = no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/forbidden-dependencies/playwright-request"),
    );
    let root = root.to_str().unwrap();
    let check = run(&["check", "--root", root, "--format", "json"]);
    assert_eq!(check.status.code(), Some(1));
    insta::assert_snapshot!(
        "forbidden_dependencies_playwright_request",
        serde_json::to_string_pretty(&json(&check)).unwrap()
    );

    let plan = run(&[
        "tests",
        "plan",
        "playwright",
        "--root",
        root,
        "--format",
        "json",
        "--changed-file",
        "src/server/orders.ts",
        "--full-suite-threshold",
        "off",
    ]);
    assert!(plan.status.success());
    let report = json(&plan);
    assert_eq!(report["fallback_triggered"], false);
    assert!(
        report["selected_tests"]
            .as_array()
            .unwrap()
            .iter()
            .any(|test| test["test_file"] == "e2e/orders.spec.ts"),
        "{report}"
    );
}
