use crate::common::{fixture, run, stdout};
use serde_json::Value;

fn report(args: &[&str]) -> Value {
    let root = fixture("playwright-backend-route-closure");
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
