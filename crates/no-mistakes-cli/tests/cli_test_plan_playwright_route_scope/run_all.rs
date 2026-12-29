fn run_all_args(file: &str) -> [&str; 8] {
    [
        "tests",
        "plan",
        "playwright",
        "--full-suite-threshold=off",
        "--changed-file",
        file,
        "--environment",
        "all",
    ]
}

#[test]
fn run_all_keeps_partial_project_diagnostics_without_dependency_traversal() {
    let fixture_name = "playwright-partial-projects";
    let args = run_all_args("src/title.ts");
    let plan = report_for(fixture_name, &args);
    assert_eq!(
        plan["selected_tests"][0]["test_file"],
        "browser/orders.spec.ts"
    );
    assert_eq!(plan["warnings"][0]["line"], 6);
    let root = fixture(fixture_name);
    let mut strict = args.to_vec();
    strict.extend([
        "--root",
        root.to_str().unwrap(),
        "--unresolved-config",
        "error",
        "--json",
    ]);
    let output = run(&strict);
    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
    assert!(String::from_utf8_lossy(&output.stderr)
        .contains("Cannot determine all Playwright projects"));
}

#[test]
fn run_all_uses_discovered_config_paths_for_globs() {
    let args = run_all_args("e2e/a.spec.ts");
    let mut strict = args.to_vec();
    strict.extend(["--unresolved-config", "error"]);
    for input in [args.as_slice(), strict.as_slice()] {
        let plan = report_for("playwright-run-all-glob", input);
        assert_eq!(plan["selected_tests"][0]["test_file"], "e2e/a.spec.ts");
        assert_eq!(plan["warnings"], json!([]));
    }
}
