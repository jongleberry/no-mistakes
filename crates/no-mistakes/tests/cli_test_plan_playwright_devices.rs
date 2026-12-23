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
