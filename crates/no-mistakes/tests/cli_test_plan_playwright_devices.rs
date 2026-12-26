// no-mistakes-disable-file test-correspondence: CLI subprocess test exercises the compiled no-mistakes binary
use crate::common::{fixture, run, stdout};
use serde_json::{json, Value};

// This spec opens an absolute URL, so it reaches the page only through the root `baseURL`.
const SPEC: &str = "e2e/cart.spec.ts";

fn report(args: &[&str]) -> Value {
    let root = fixture("playwright-device-descriptors");
    let mut full = args.to_vec();
    full.extend_from_slice(&["--root", root.to_str().unwrap()]);
    let output = run(&full);
    assert_eq!(output.status.code(), Some(0), "{args:?}: {output:?}");
    serde_json::from_str(&stdout(&output)).unwrap()
}

#[test]
fn the_generated_device_projects_inherit_the_root_base_url_and_test_id_attribute() {
    let plan = report(&[
        "tests",
        "plan",
        "playwright",
        "--changed-file",
        "app/cart/page.tsx",
        "--format",
        "json",
    ]);
    assert_eq!(plan["selected_tests"][0]["test_file"], SPEC, "{plan}");
    assert_eq!(plan["fallback_triggered"], false);

    let coverage = report(&["playwright", "check", "--json"]);
    assert_eq!(coverage["summary"]["uncoveredRoutes"], 0, "{coverage}");
    assert_eq!(coverage["summary"]["coveredSelectors"], 1, "{coverage}");

    let check = report(&["check", "--format", "json"]);
    assert_eq!(check["rules"], json!([]), "{check}");
}

#[test]
fn changed_playwright_storage_state_selects_only_the_consuming_project() {
    let root = fixture("lark-projects");
    let output = run(&[
        "tests",
        "plan",
        "playwright",
        "--changed-file",
        "feather/state.json",
        "--root",
        root.to_str().unwrap(),
        "--format",
        "json",
    ]);
    assert!(output.status.success(), "{output:?}");
    let plan: Value = serde_json::from_str(&stdout(&output)).unwrap();
    let selected = plan["selected_tests"].as_array().unwrap();
    assert_eq!(selected.len(), 1, "{plan}");
    assert_eq!(selected[0]["test_file"], "feather/e2e/robin.spec.ts");
    assert_eq!(selected[0]["targets"][0]["project"], "robin");
    assert!(plan.get("unaccounted_changed_files").is_none());
    assert_eq!(plan["fallback_triggered"], false);
}

#[test]
fn changed_playwright_storage_state_preserves_root_inheritance() {
    let root = fixture("lark-projects");
    let output = run(&[
        "tests",
        "plan",
        "playwright",
        "--changed-file",
        "feather/common.json",
        "--root",
        root.to_str().unwrap(),
        "--format",
        "json",
    ]);
    assert!(output.status.success(), "{output:?}");
    let plan: Value = serde_json::from_str(&stdout(&output)).unwrap();
    let files = plan["selected_tests"]
        .as_array()
        .unwrap()
        .iter()
        .map(|test| test["test_file"].as_str().unwrap())
        .collect::<Vec<_>>();
    assert_eq!(
        files,
        ["feather/e2e/seed.spec.ts", "feather/e2e/wren.spec.ts"]
    );
}
