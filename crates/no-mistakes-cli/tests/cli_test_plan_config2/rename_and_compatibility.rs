#[test]
fn test_plan_playwright_queue_rename_scoped_by_binding() {
    // Two specs share the same job name ("sync") via different queue
    // bindings — emailQueue.add vs billingQueue.add. A diff renaming
    // `emailQueue.add("sync")` must surface only the emailQueue spec and
    // leave the billingQueue spec alone. Without binding scope both would
    // collide on the bare `("job", "sync")` tuple.
    let plan = run_rename_plan("playwright-queue-binding-scope");
    assert_rename_surfaces(&plan, "tests/e2e/email.spec.ts", "queue");
    let selected: Vec<&str> = plan["selected_tests"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v["test_file"].as_str().unwrap())
        .collect();
    assert!(
        !selected.contains(&"tests/e2e/billing.spec.ts"),
        "billing.spec.ts uses billingQueue.add(\"sync\") and must not be flagged when the diff only touches emailQueue: {:?}",
        selected
    );
}

#[test]
fn test_plan_playwright_http_rename_targets_old_path_tests() {
    // Diff renames a client.get('/api/old') -> client.get('/api/new') in
    // backend source while a spec still calls the old path via
    // request.get. The spec must surface in the coverage group with
    // `via: ["http"]`.
    let plan = run_rename_plan("playwright-http-rename");
    assert_rename_surfaces(&plan, "tests/e2e/users.spec.ts", "http");
}

#[test]
fn test_plan_vitest_deprecated_dependencies_key_still_triggers() {
    // The fixture uses the deprecated `dependencies` key; backward compat
    // should preserve the trigger behaviour identical to `fullSuiteTriggers`.
    let root = fixture("test-plan-config");
    let output = run(&[
        "test",
        "plan",
        "vitest",
        "--root",
        root.to_str().unwrap(),
        "--changed-file",
        "web/app/page.tsx",
        "--json",
    ]);
    assert!(output.status.success());
    let plan: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    // The existing fixture uses the deprecated `dependencies` key — verify
    // backward compat: the trigger still fires.
    assert_eq!(plan["fallback_triggered"], true);
    assert!(plan["fallback_reason"]
        .as_str()
        .unwrap()
        .contains("web project dependency changed"));
}
