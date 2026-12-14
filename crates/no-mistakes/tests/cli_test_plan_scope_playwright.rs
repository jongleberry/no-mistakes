// no-mistakes-disable-file test-correspondence: CLI subprocess test exercises the compiled no-mistakes binary
use crate::common;

use crate::saved_fixture::materialize;
use common::{run, stdout};
use std::path::PathBuf;

fn apps_fixture() -> PathBuf {
    no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/test-plan/plan-scope-playwright-apps"),
    )
}

fn routes_fixture() -> PathBuf {
    no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/test-plan/plan-scope-playwright-routes"),
    )
}

fn default_selectors_fixture() -> PathBuf {
    no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/test-plan/plan-scope-playwright-default-selectors"),
    )
}

fn run_plan(args: &[&str]) -> serde_json::Value {
    let output = run(args);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        output.status.success(),
        "command failed ({args:?}):\nstderr: {stderr}\nstdout: {}",
        String::from_utf8_lossy(&output.stdout)
    );
    serde_json::from_str(&stdout(&output))
        .unwrap_or_else(|err| panic!("invalid JSON ({err}): {}", stdout(&output)))
}

#[test]
fn legacy_react_frontend_root_does_not_suppress_nextjs_route_fallback() {
    let root = apps_fixture();
    let root_str = root.to_str().unwrap();

    let plan = run_plan(&[
        "tests",
        "plan",
        "playwright",
        "--root",
        root_str,
        "--changed-file",
        "web/src/users.ts",
        "--format",
        "json",
    ]);
    let selected: Vec<&str> = plan["selected_tests"]
        .as_array()
        .unwrap()
        .iter()
        .map(|test| test["test_file"].as_str().unwrap())
        .collect();
    assert!(selected.contains(&"e2e/users.spec.ts"), "{plan:#}");
}

#[test]
fn dot_selector_roots_with_selector_include_keeps_components_and_bounds_inventory() {
    let root = apps_fixture();
    let root_str = root.to_str().unwrap();

    let plan = run_plan(&[
        "tests",
        "plan",
        "playwright",
        "--root",
        root_str,
        "--config",
        ".no-mistakes.dot-selector.yml",
        "--changed-file",
        "web/src/save.ts",
        "--format",
        "json",
    ]);
    let selected: Vec<&str> = plan["selected_tests"]
        .as_array()
        .unwrap()
        .iter()
        .map(|test| test["test_file"].as_str().unwrap())
        .collect();
    assert!(selected.contains(&"e2e/save.spec.ts"), "{plan:#}");

    let noise_plan = run_plan(&[
        "tests",
        "plan",
        "playwright",
        "--root",
        root_str,
        "--config",
        ".no-mistakes.dot-selector.yml",
        "--changed-file",
        "unrelated/noise.ts",
        "--format",
        "json",
    ]);
    assert!(
        noise_plan["selected_tests"].as_array().unwrap().is_empty(),
        "{noise_plan:#}"
    );
    // Excluded unrelated/noise.ts adds 1 explicit input when passed directly, whereas save.ts did not include noise.ts.
    assert!(
        plan["inventory"]["total_files"].as_u64().unwrap()
            < noise_plan["inventory"]["total_files"].as_u64().unwrap(),
        "{plan:#} vs {noise_plan:#}"
    );
}

#[test]
fn partially_bound_multi_app_playwright_keeps_default_app_routes_in_scope() {
    let root = apps_fixture();
    let root_str = root.to_str().unwrap();

    let plan = run_plan(&[
        "tests",
        "plan",
        "playwright",
        "--root",
        root_str,
        "--config",
        ".no-mistakes.multi-app.yml",
        "--changed-file",
        "admin/src/admin-users.ts",
        "--format",
        "json",
    ]);
    let selected: Vec<&str> = plan["selected_tests"]
        .as_array()
        .unwrap()
        .iter()
        .map(|test| test["test_file"].as_str().unwrap())
        .collect();
    assert!(selected.contains(&"e2e/admin.spec.ts"), "{plan:#}");
}

#[test]
fn fallback_route_dir_dot_frontend_boundaries_and_dot_slash_selector_exclude_match_graph() {
    let root = routes_fixture();
    let root_str = root.to_str().unwrap();

    // 1. Default fallback `app` directory still seeds route pages when no Next.js app is configured.
    let fallback_plan = run_plan(&[
        "tests",
        "plan",
        "playwright",
        "--root",
        root_str,
        "--changed-file",
        "src/orders.ts",
        "--format",
        "json",
    ]);
    assert_eq!(
        fallback_plan["selected_tests"][0]["test_file"], "e2e/orders.spec.ts",
        "{fallback_plan:#}"
    );

    // 2. `frontendRoot: .` seeds route boundary files (`loading.tsx`) alongside `page.tsx`.
    let boundary_plan = run_plan(&[
        "tests",
        "plan",
        "playwright",
        "--root",
        root_str,
        "--config",
        ".no-mistakes.dot-frontend.yml",
        "--changed-file",
        "src/spinner.ts",
        "--format",
        "json",
    ]);
    assert_eq!(
        boundary_plan["selected_tests"][0]["test_file"], "e2e/orders.spec.ts",
        "{boundary_plan:#}"
    );

    // 3. `selectorExclude: ["./components/**"]` keeps `./` literal behavior matching fact collection.
    let selector_plan = run_plan(&[
        "tests",
        "plan",
        "playwright",
        "--root",
        root_str,
        "--config",
        ".no-mistakes.dot-slash-exclude.yml",
        "--changed-file",
        "src/badge.ts",
        "--format",
        "json",
    ]);
    assert_eq!(
        selector_plan["selected_tests"][0]["test_file"], "e2e/orders.spec.ts",
        "{selector_plan:#}"
    );
}

#[test]
fn default_selector_roots_seed_app_components_when_only_shared_project_configured() {
    let root = default_selectors_fixture();
    let root_str = root.to_str().unwrap();

    let plan = run_plan(&[
        "tests",
        "plan",
        "playwright",
        "--root",
        root_str,
        "--changed-file",
        "shared/label.ts",
        "--format",
        "json",
    ]);
    assert_eq!(
        plan["selected_tests"][0]["test_file"], "e2e/save.spec.ts",
        "{plan:#}"
    );
}

#[test]
fn explicit_gitignored_input_keeps_final_playwright_selector_facts() {
    let fixture = materialize("test-plan", "plan-scope-playwright-explicit-ignored");
    let root = fixture.path();
    let root_str = root.to_str().unwrap();

    let plan = run_plan(&[
        "tests",
        "plan",
        "playwright",
        "--root",
        root_str,
        "--changed-file",
        "app/generated.tsx",
        "--format",
        "json",
    ]);

    assert_eq!(
        plan["selected_tests"][0]["test_file"], "e2e/generated.spec.ts",
        "{plan:#}"
    );
    assert_eq!(
        plan["selected_tests"][0]["reasons"][0]["via"],
        serde_json::json!(["selector"]),
        "{plan:#}"
    );
}

#[test]
fn playwright_winning_list_skips_invalid_template_keyed_defaults() {
    let root = common::fixture("playwright-replaced-template");
    let output = run(&[
        "tests",
        "plan",
        "playwright",
        "--root",
        root.to_str().unwrap(),
        "--changed-file",
        "app/orders/page.tsx",
        "--unresolved-config",
        "error",
        "--json",
    ]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let plan: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert_eq!(
        plan["selected_tests"][0]["test_file"],
        "browser/orders.spec.ts"
    );
    assert_eq!(plan["fallback_triggered"], false);
}

#[test]
fn playwright_check_rejects_unreadable_projects_in_wrapped_default_export() {
    let root = common::fixture("playwright-wrapped-report");
    let output = run(&[
        "playwright",
        "check",
        "--root",
        root.to_str().unwrap(),
        "--json",
    ]);
    let error = String::from_utf8_lossy(&output.stderr);
    assert!(!output.status.success(), "{error}");
    assert!(output.stdout.is_empty());
    assert!(
        error.contains("cannot determine Playwright projects"),
        "{error}"
    );
}

#[test]
fn playwright_initializer_mutation_keeps_known_projects_and_warns() {
    let root = common::fixture("playwright-initializer-mutation");
    let args = [
        "tests",
        "plan",
        "playwright",
        "--root",
        root.to_str().unwrap(),
        "--changed-file",
        "app/orders/page.tsx",
        "--json",
    ];
    let plan = run_plan(&args);
    assert_eq!(plan["fallback_triggered"], true, "{plan}");
    assert_eq!(plan["warnings"][0]["type"], "test-config-fallback");
    assert_eq!(plan["warnings"][0]["file"], "playwright.config.ts");
    assert_eq!(
        plan["selected_tests"][0]["test_file"],
        "browser/orders.spec.ts"
    );
    let strict = run(&[&args[..], &["--unresolved-config", "error"]].concat());
    assert_eq!(strict.status.code(), Some(2));
    assert!(strict.stdout.is_empty());
    assert!(String::from_utf8_lossy(&strict.stderr)
        .contains("Cannot determine all Playwright projects"));
}

#[test]
fn playwright_run_all_rejects_an_effective_directory_getter() {
    let root = common::fixture("playwright-runner-directory");
    let output = run(&[
        "tests",
        "plan",
        "playwright",
        "--environment",
        "all",
        "--changed-file",
        "tests/login.spec.ts",
        "--root",
        root.to_str().unwrap(),
        "--json",
    ]);
    let error = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(2), "{error}");
    assert!(output.stdout.is_empty());
    assert!(
        error.contains("unsupported method or accessor for testDir (project mobile)"),
        "{error}"
    );
}

#[test]
fn vitest_fallback_reserves_playwright_siblings_of_directory_getters() {
    let root = common::fixture("playwright-sibling-reservation");
    let plan = run_plan(&[
        "tests",
        "plan",
        "vitest",
        "--root",
        root.to_str().unwrap(),
        "--changed-file",
        "browser/orders.spec.ts",
        "--changed-file",
        "unit/prices.spec.ts",
        "--json",
    ]);
    assert_eq!(
        plan["selected_tests"].as_array().unwrap().len(),
        1,
        "{plan}"
    );
    assert_eq!(
        plan["selected_tests"][0]["test_file"],
        "unit/prices.spec.ts"
    );
}

#[test]
fn playwright_explicit_directories_skip_the_root_getter() {
    let root = common::fixture("playwright-inherited-directory");
    let path = root.to_str().unwrap();
    let plan = run_plan(&[
        "tests",
        "plan",
        "playwright",
        "--root",
        path,
        "--environment",
        "all",
        "--changed-file",
        "browser/orders.spec.ts",
        "--json",
    ]);
    let report = run_plan(&["playwright", "tests", "--root", path, "--json"]);
    for (items, key) in [
        (&plan["selected_tests"], "test_file"),
        (&report["tests"], "file"),
    ] {
        let files: Vec<_> = items
            .as_array()
            .unwrap()
            .iter()
            .map(|item| item[key].as_str().unwrap())
            .collect();
        assert_eq!(files, ["browser/orders.spec.ts", "mobile/pay.spec.ts"]);
    }
}

#[test]
fn playwright_fresh_factory_literals_resolve_strict_plans_across_array_and_spread_helpers() {
    let root = common::fixture("playwright-fresh-factory-literals");
    for config in [".no-mistakes.yml", "spread-fresh.yml"] {
        let plan = run_plan(&[
            "tests",
            "plan",
            "playwright",
            "--root",
            root.to_str().unwrap(),
            "--config",
            config,
            "--changed-file",
            "app/orders/page.tsx",
            "--unresolved-config",
            "error",
            "--json",
        ]);
        assert_eq!(plan["fallback_triggered"], false, "{config}: {plan}");
        assert_eq!(plan["warnings"], serde_json::json!([]), "{config}: {plan}");
        assert_eq!(
            plan["selected_tests"][0]["test_file"],
            "fresh/orders.spec.ts",
            "{config}: {plan}"
        );
    }
    for config in [
        "array-ref.yml",
        "spread-ref.yml",
        "array-branch.yml",
        "spread-branch.yml",
        "array-mutation.yml",
        "spread-mutation.yml",
    ] {
        let strict = run(&[
            "tests",
            "plan",
            "playwright",
            "--root",
            root.to_str().unwrap(),
            "--config",
            config,
            "--changed-file",
            "app/orders/page.tsx",
            "--unresolved-config",
            "error",
            "--json",
        ]);
        assert_eq!(strict.status.code(), Some(2), "{config}");
        assert!(strict.stdout.is_empty(), "{config}");
        assert!(
            String::from_utf8_lossy(&strict.stderr)
                .contains("Cannot determine all Playwright projects"),
            "{config}: {}",
            String::from_utf8_lossy(&strict.stderr)
        );
    }
}

#[test]
fn playwright_implicit_coercion_and_getters_fail_strict_plans_while_controls_pass() {
    let root = common::fixture("playwright-implicit-coercion");
    let plan = run_plan(&[
        "tests",
        "plan",
        "playwright",
        "--root",
        root.to_str().unwrap(),
        "--changed-file",
        "app/orders/page.tsx",
        "--unresolved-config",
        "error",
        "--json",
    ]);
    assert_eq!(plan["fallback_triggered"], false, "{plan}");
    assert_eq!(plan["warnings"], serde_json::json!([]), "{plan}");
    assert_eq!(plan["selected_tests"][0]["test_file"], "browser/orders.spec.ts");

    let node_process_plan = run_plan(&[
        "tests",
        "plan",
        "playwright",
        "--root",
        root.to_str().unwrap(),
        "--config",
        "node-process-import.yml",
        "--changed-file",
        "app/orders/page.tsx",
        "--unresolved-config",
        "error",
        "--json",
    ]);
    assert_eq!(node_process_plan["fallback_triggered"], false, "{node_process_plan}");
    assert_eq!(node_process_plan["warnings"], serde_json::json!([]), "{node_process_plan}");
    assert_eq!(
        node_process_plan["selected_tests"][0]["test_file"],
        "browser/orders.spec.ts"
    );

    for config in ["template-coercion.yml", "getter-in-guard.yml"] {
        let strict = run(&[
            "tests",
            "plan",
            "playwright",
            "--root",
            root.to_str().unwrap(),
            "--config",
            config,
            "--changed-file",
            "app/orders/page.tsx",
            "--unresolved-config",
            "error",
            "--json",
        ]);
        assert_eq!(strict.status.code(), Some(2), "{config}");
        assert!(strict.stdout.is_empty(), "{config}");
        assert!(
            String::from_utf8_lossy(&strict.stderr)
                .contains("Cannot determine all Playwright projects"),
            "{config}: {}",
            String::from_utf8_lossy(&strict.stderr)
        );
    }
}
