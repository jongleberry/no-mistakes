#[test]
fn playwright_opaque_project_spread_rejects_unknown_directory() {
    let root = fixture("playwright-opaque-project-spread");
    let output = run(&[
        "playwright",
        "tests",
        "--root",
        root.to_str().unwrap(),
        "--json",
    ]);
    let error = String::from_utf8_lossy(&output.stderr);
    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
    assert!(
        error.contains("cannot determine Playwright projects"),
        "{error}"
    );
}

#[test]
fn playwright_root_spread_replaces_stale_route_edges() {
    let name = "playwright-root-order";
    let edges = report_for(name, &["playwright", "edges"]);
    let graph = report_for(name, &["dependents", "app/orders/page.tsx"]);
    assert_eq!(edges["edges"], json!([]));
    assert_eq!(graph["files"], json!([]));
    let tests = report_for(name, &["playwright", "tests"]);
    insta::assert_snapshot!(
        "playwright_root_spread",
        serde_json::to_string_pretty(&json!({
            "tests": tests, "edges": edges, "graph": graph,
        }))
        .unwrap()
    );
}

#[test]
fn playwright_root_spread_preserves_indirect_project_options() {
    let fixture_name = "playwright-root-project-options";
    let selectors = report_for(fixture_name, &["dependents", "app/save.tsx"]);
    assert_eq!(selectors["files"][0]["path"], "desktop/home.spec.ts");
    assert_eq!(selectors["files"][0]["via"], json!(["selector"]));
    let graph = report_for(fixture_name, &["dependents", "app/orders/page.tsx"]);
    assert_eq!(graph["files"], json!([]));
    let plan = report_for(
        fixture_name,
        &[
            "tests",
            "plan",
            "playwright",
            "--changed-file",
            "desktop/home.spec.ts",
        ],
    );
    assert_eq!(
        plan["selected_tests"][0]["test_file"],
        "desktop/home.spec.ts"
    );
}

#[test]
fn playwright_opaque_matchers_keep_custom_extension_candidates() {
    let name = "playwright-root-opaque-pattern";
    let report = report_for(name, &["playwright", "edges"]);
    assert_eq!(
        report["edges"][0]["testFile"], "desktop/orders.pw.ts",
        "{report}"
    );
    let root = fixture(name);
    let output = run(&[
        "playwright",
        "check",
        "--root",
        root.to_str().unwrap(),
        "--json",
    ]);
    assert_eq!(output.status.code(), Some(1));
    let report: Value = serde_json::from_str(&stdout(&output)).unwrap();
    insta::assert_snapshot!(
        "playwright_opaque_matchers",
        serde_json::to_string_pretty(&report).unwrap()
    );
    assert!(
        report["warnings"].to_string().contains("testMatch"),
        "{report}"
    );
}

#[test]
fn playwright_nested_matcher_uncertainty_keeps_runner_and_graph_candidates() {
    let name = "playwright-nested-opaque-pattern";
    let file = "desktop/orders.pw.ts";
    let plan = report_for(
        name,
        &["tests", "plan", "playwright", "--changed-file", file],
    );
    assert_eq!(plan["selected_tests"][0]["test_file"], file, "{plan}");
    assert!(plan["warnings"].to_string().contains("testMatch"), "{plan}");
    let graph = report_for(name, &["dependents", "app/orders/page.tsx"]);
    assert_eq!(graph["files"][0]["path"], file, "{graph}");
}

#[test]
fn playwright_matcher_getters_warn_and_keep_candidates() {
    let file = "tests/orders.pw.ts";
    let plan = report_for(
        "playwright-matcher-getters",
        &["tests", "plan", "playwright", "--changed-file", file],
    );
    assert_eq!(plan["selected_tests"][0]["test_file"], file, "{plan}");
    for key in ["testMatch", "testIgnore"] {
        assert!(plan["warnings"].to_string().contains(key), "{plan}");
    }
}

#[test]
fn playwright_nested_fallback_keeps_confirmed_owner() {
    let file = "tests/desktop/login.spec.ts";
    let plan = report_for(
        "playwright-nested-owners",
        &["tests", "plan", "playwright", "--changed-file", file],
    );
    let targets = plan["execution_targets"].as_array().unwrap();
    assert_eq!(targets.len(), 2, "{plan}");
    for config in ["general.config.ts", "desktop.config.ts"] {
        assert!(
            targets
                .iter()
                .any(|target| { target["config"] == config && target["test_files"][0] == file }),
            "{plan}"
        );
    }
}
