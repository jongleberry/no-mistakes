#[test]
fn test_plan_vitest_rejects_coverage_group() {
    let root = fixture("test-plan-config");
    let output = run(&[
        "test",
        "plan",
        "vitest",
        "--root",
        root.to_str().unwrap(),
        "--changed-file",
        "source.ts",
        "--environment",
        "coverage-only",
        "--json",
    ]);

    assert!(!output.status.success());
    let stderr = String::from_utf8(output.stderr.clone()).unwrap();
    assert!(stderr.contains("vitest test plans do not support the coverage group"));
}

#[test]
fn test_plan_playwright_uses_coverage_group() {
    let root = fixture("playwright-impact-routing");
    let output = run(&[
        "test",
        "plan", "playwright",
        "--full-suite-threshold=off",
        "--root",
        root.to_str().unwrap(),
        "--changed-file",
        "web/components/UserCard.tsx",
        "--json",
    ]);

    assert!(output.status.success());
    let plan: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert_eq!(plan["fallback_triggered"], false);
    assert_eq!(plan["selected_tests"].as_array().unwrap().len(), 1);
    assert_eq!(plan["groups"][0]["type"], "direct");
    assert!(plan["groups"][0]["limit"].is_null());
    assert_eq!(plan["groups"][1]["type"], "coverage");
    assert!(plan["groups"][1]["limit"].is_null());
    assert_eq!(plan["groups"][1]["selected"][0], "tests/e2e/routes.spec.ts");
    assert_eq!(
        only_reason_via(&plan, "tests/e2e/routes.spec.ts"),
        vec!["dependency", "route"]
    );
}
