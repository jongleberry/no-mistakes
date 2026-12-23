use crate::common::{fixture, run, stdout};
use crate::saved_fixture;
use serde_json::{json, Value};

fn report(args: &[&str]) -> Value {
    report_for("playwright-backend-route-closure", args)
}

fn report_for(fixture_name: &str, args: &[&str]) -> Value {
    let root = fixture(fixture_name);
    report_at_root(&root, args)
}

fn report_at_root(root: &std::path::Path, args: &[&str]) -> Value {
    let mut args = args.to_vec();
    args.extend(["--root", root.to_str().unwrap(), "--json"]);
    let output = run(&args);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_str(&stdout(&output)).unwrap()
}

fn changed_backend_files(config: Option<&str>) -> Value {
    let mut args = vec!["tests", "plan", "playwright"];
    if let Some(config) = config {
        args.extend(["--config", config]);
    }
    args.extend([
        "--changed-file",
        "backend/workers/email.ts",
        "--changed-file",
        "backend/services/billing.ts",
    ]);
    report(&args)
}

#[test]
fn scopes_server_graph_and_backend_warnings_to_route_import_closure() {
    let plan = changed_backend_files(None);
    let warnings = plan["warnings"].as_array().unwrap();
    let unreachable: Vec<_> = warnings
        .iter()
        .filter(|warning| warning["type"] == "playwright-backend-unreachable")
        .collect();
    assert_eq!(unreachable.len(), 1);
    assert_eq!(unreachable[0]["file"], "backend/services/billing.ts");
    assert!(warnings
        .iter()
        .all(|warning| warning["file"] != "backend/workers/email.ts"));
    insta::assert_snapshot!(
        "playwright_backend_route_closure_scoped",
        serde_json::to_string_pretty(&plan).unwrap()
    );
}

#[test]
fn keeps_project_scope_graph_and_warnings_without_routes() {
    let scoped = changed_backend_files(None);
    let unscoped = changed_backend_files(Some("no-routes.yml"));
    let warnings = unscoped["warnings"].as_array().unwrap();
    let unreachable_files: Vec<_> = warnings
        .iter()
        .filter(|warning| warning["type"] == "playwright-backend-unreachable")
        .map(|warning| warning["file"].as_str().unwrap())
        .collect();
    assert_eq!(
        unreachable_files,
        vec!["backend/services/billing.ts", "backend/workers/email.ts"]
    );
    assert!(
        scoped["inventory"]["total_files"].as_u64().unwrap()
            < unscoped["inventory"]["total_files"].as_u64().unwrap()
    );
    assert!(
        scoped["inventory"]["sources"]["projects"].as_u64().unwrap()
            < unscoped["inventory"]["sources"]["projects"]
                .as_u64()
                .unwrap()
    );
    insta::assert_snapshot!(
        "playwright_backend_route_closure_unscoped",
        serde_json::to_string_pretty(&unscoped).unwrap()
    );
}

#[test]
fn route_closure_membership_not_graph_membership_controls_the_warning() {
    let plan = changed_backend_files(Some("overlapping-library.yml"));
    let unreachable_files: Vec<_> = plan["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|warning| warning["type"] == "playwright-backend-unreachable")
        .map(|warning| warning["file"].as_str().unwrap())
        .collect();
    assert_eq!(unreachable_files, vec!["backend/services/billing.ts"]);
}

#[test]
fn effective_http_backend_pattern_seeds_handlers_outside_project_routes() {
    let plan = report_for(
        "playwright-backend-route-closure-http",
        &[
            "tests",
            "plan",
            "playwright",
            "--changed-file",
            "backend/handlers/catalog.ts",
        ],
    );
    assert_eq!(
        plan["selected_tests"][0]["test_file"], "e2e/catalog.spec.ts",
        "{plan:#}"
    );
    assert_eq!(
        plan["selected_tests"][0]["reasons"],
        json!([{
            "changed_file": "backend/handlers/catalog.ts",
            "path": [
                "backend/handlers/catalog.ts",
                "web/http/catalog.ts",
                "web/app/catalog/page.tsx",
                "e2e/catalog.spec.ts",
            ],
            "via": ["http", "dependency", "route"],
        }])
    );
}

#[test]
fn explicit_gitignored_route_input_remains_a_route_seed() {
    let source = fixture("playwright-backend-route-closure-http");
    let materialized = saved_fixture::materialize_path(&source);
    let plan = report_at_root(
        materialized.path(),
        &[
            "tests",
            "plan",
            "playwright",
            "--changed-file",
            "backend/api/ignored.ts",
        ],
    );
    let backend_inventory = plan["inventory"]["projects"]
        .as_array()
        .unwrap()
        .iter()
        .find(|project| project["name"] == "backend")
        .unwrap();
    assert_eq!(backend_inventory["files"], 2, "{plan:#}");
    assert_eq!(
        plan["selected_tests"][0]["test_file"], "e2e/ignored.spec.ts",
        "{plan:#}"
    );
    assert_eq!(
        plan["selected_tests"][0]["reasons"],
        json!([{
            "changed_file": "backend/api/ignored.ts",
            "path": [
                "backend/api/ignored.ts",
                "web/http/ignored.ts",
                "web/app/ignored/page.tsx",
                "e2e/ignored.spec.ts",
            ],
            "via": ["http", "dependency", "route"],
        }])
    );
}

#[test]
fn inactive_http_backend_pattern_does_not_seed_handlers_outside_project_routes() {
    let plan = report_for(
        "playwright-backend-route-closure-http",
        &[
            "tests",
            "plan",
            "playwright",
            "--config",
            "no-backend-prefixes.yml",
            "--changed-file",
            "backend/handlers/catalog.ts",
        ],
    );
    assert_eq!(plan["selected_tests"], json!([]), "{plan:#}");
    assert!(plan["warnings"].as_array().unwrap().iter().all(|warning| {
        warning["type"] != "playwright-backend-unreachable"
            || warning["file"] != "backend/handlers/catalog.ts"
    }));
}

#[test]
fn prefixless_route_consistency_backend_pattern_seeds_handlers_outside_project_routes() {
    let plan = report_for(
        "playwright-backend-route-closure-http",
        &[
            "tests",
            "plan",
            "playwright",
            "--config",
            "no-backend-prefixes-route-consistency.yml",
            "--changed-file",
            "backend/handlers/catalog.ts",
        ],
    );
    assert_eq!(
        plan["selected_tests"][0]["test_file"], "e2e/catalog.spec.ts",
        "{plan:#}"
    );
    assert_eq!(
        plan["selected_tests"][0]["reasons"],
        json!([{
            "changed_file": "backend/handlers/catalog.ts",
            "path": [
                "backend/handlers/catalog.ts",
                "web/app/catalog/page.tsx",
                "e2e/catalog.spec.ts",
            ],
            "via": ["route", "route"],
        }])
    );
}

#[cfg(unix)]
#[test]
fn unreadable_route_closure_falls_back_to_project_scope_warnings() {
    use std::os::unix::fs::PermissionsExt;

    struct RestorePermissions(std::path::PathBuf, std::fs::Permissions);
    impl Drop for RestorePermissions {
        fn drop(&mut self) {
            std::fs::set_permissions(&self.0, self.1.clone()).unwrap();
        }
    }

    let source = fixture("playwright-backend-route-closure");
    let materialized = saved_fixture::materialize_path(&source);
    let route = materialized.path().join("backend/api/billing.ts");
    let restore = RestorePermissions(
        route.clone(),
        std::fs::metadata(&route).unwrap().permissions(),
    );
    std::fs::set_permissions(&route, std::fs::Permissions::from_mode(0o000)).unwrap();
    if std::fs::read(&route).is_ok() {
        return;
    }

    let plan = report_at_root(
        materialized.path(),
        &[
            "tests",
            "plan",
            "playwright",
            "--changed-file",
            "backend/services/billing.ts",
        ],
    );
    drop(restore);
    let unreachable_files: Vec<_> = plan["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|warning| warning["type"] == "playwright-backend-unreachable")
        .map(|warning| warning["file"].as_str().unwrap())
        .collect();
    assert_eq!(
        unreachable_files,
        vec!["backend/services/billing.ts"],
        "{plan:#}"
    );
}

#[test]
fn vitest_keeps_project_scope_seeding_for_server_projects_with_routes() {
    let plan = report(&[
        "tests",
        "plan",
        "vitest",
        "--changed-file",
        "backend/workers/email.ts",
    ]);
    assert_eq!(plan["inventory"]["sources"]["projects"], 104);
    assert_eq!(plan["inventory"]["total_files"], 104);
}

#[test]
fn imported_projects_keep_the_runner_inventory_during_graph_preparation() {
    let plan = report_for(
        "playwright-imported-projects",
        &[
            "tests",
            "plan",
            "playwright",
            "--changed-file",
            "src/path.ts",
        ],
    );
    assert_eq!(
        plan["selected_tests"][0]["test_file"], "browser/orders.spec.ts",
        "{plan}"
    );
}

#[test]
fn imported_projects_keep_route_only_dependents_and_test_targets() {
    let fixture = "playwright-imported-projects";
    let page = "app/orders/page.tsx";
    let plan = report_for(
        fixture,
        &["tests", "plan", "playwright", "--changed-file", page],
    );
    let graph = report_for(fixture, &["dependents", page]);
    // orders.spec.ts opens the page through an imported constant.
    for (index, spec) in ["browser/orders.spec.ts", "browser/route.spec.ts"]
        .into_iter()
        .enumerate()
    {
        let selected = &plan["selected_tests"][index];
        assert_eq!(selected["test_file"], spec, "{plan}");
        assert_eq!(selected["reasons"][0]["via"], json!(["route"]));
        assert_eq!(selected["targets"][0]["project"], "browser");
        assert_eq!(graph["files"][index]["path"], spec, "{graph}");
        assert_eq!(graph["files"][index]["via"], json!(["route-test"]));
    }
}

#[test]
fn imported_projects_keep_direct_imports_for_unresolved_factories() {
    let plan = report_for(
        "playwright-factory-arguments",
        &[
            "tests",
            "plan",
            "playwright",
            "--changed-file",
            "src/path.ts",
        ],
    );
    assert_eq!(
        plan["selected_tests"][0]["test_file"], "browser/orders.spec.ts",
        "{plan}"
    );
}

#[test]
fn imported_projects_keep_package_aliases_and_project_base_url() {
    let plan = report_for(
        "playwright-scoped-projects",
        &[
            "tests",
            "plan",
            "playwright",
            "--changed-file",
            "app/orders/page.tsx",
        ],
    );
    let selected = plan["selected_tests"].as_array().unwrap();
    assert_eq!(selected.len(), 2, "{plan}");
    assert_eq!(
        selected[0]["test_file"], "suite/browser/route.spec.ts",
        "{plan}"
    );
    assert_eq!(
        selected[1]["test_file"], "suite/inherited/orders.spec.ts",
        "{plan}"
    );
    let targets = selected[1]["targets"].as_array().unwrap();
    let projects: Vec<_> = targets.iter().map(|target| &target["project"]).collect();
    assert_eq!(projects, ["defaults", "partial"], "{plan}");
}

#[test]
fn partial_projects_warn_for_routes_dependencies_and_impact() {
    let fixture = "playwright-partial-projects";
    let page = "app/orders/page.tsx";
    let route = report_for(
        fixture,
        &["tests", "plan", "playwright", "--changed-file", page],
    );
    let dependency = report_for(
        fixture,
        &[
            "tests",
            "plan",
            "playwright",
            "--changed-file",
            "src/title.ts",
        ],
    );
    let impact = report_for(fixture, &["tests", "impact", page]);
    assert_eq!(
        route["selected_tests"][0]["test_file"],
        "browser/orders.spec.ts"
    );
    assert_eq!(dependency["selected_tests"], json!([]));
    let graph = report_for(fixture, &["dependents", page]);
    insta::assert_snapshot!(
        "playwright_partial_projects",
        serde_json::to_string_pretty(&json!({
            "route": route,
            "dependency": dependency,
            "impact": impact,
            "graph": graph,
        }))
        .unwrap()
    );
    for plan in [route, dependency, impact] {
        assert_eq!(plan["fallback_triggered"], true, "{plan}");
        assert_eq!(plan["warnings"].as_array().unwrap().len(), 1);
        let warning = &plan["warnings"][0];
        assert_eq!(warning["type"], "test-config-fallback");
        assert_eq!(warning["file"], "playwright.config.ts");
        assert_eq!(warning["line"], 6);
        assert!(warning["message"]
            .as_str()
            .unwrap()
            .contains("inline array"));
    }
    assert_eq!(graph["files"][0]["path"], "browser/orders.spec.ts");
    assert_eq!(graph["diagnostics"].as_array().unwrap().len(), 1);
    assert_eq!(
        graph["diagnostics"][0]["kind"],
        "unresolved-playwright-projects"
    );
    assert_eq!(graph["diagnostics"][0]["config"], "playwright.config.ts");
    let imports = report_for(fixture, &["dependents", page, "--relationship", "import"]);
    assert_eq!(imports["diagnostics"], json!([]));
}

#[test]
fn partial_projects_obey_strict_config_policy() {
    let root = fixture("playwright-partial-projects");
    let output = run(&[
        "tests",
        "plan",
        "playwright",
        "--root",
        root.to_str().unwrap(),
        "--changed-file",
        "src/title.ts",
        "--unresolved-config",
        "error",
        "--json",
    ]);
    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
    assert!(String::from_utf8_lossy(&output.stderr)
        .contains("playwright.config.ts:6: Cannot determine all Playwright projects"));
}

fn run_all_args(file: &str) -> [&str; 7] {
    [
        "tests",
        "plan",
        "playwright",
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
include!("cli_test_plan_playwright_route_scope/root_order.rs");
include!("cli_test_plan_playwright_route_scope/override_diagnostics.rs");
