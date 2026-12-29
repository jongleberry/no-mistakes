use crate::common::{fixture, run, stdout};
use serde_json::Value;

fn root() -> String {
    fixture("export-name-load-effect")
        .to_str()
        .unwrap()
        .to_string()
}

fn plan_changed(changed: &str) -> Value {
    let output = run(&[
        "tests",
        "plan",
        "playwright",
        "--full-suite-threshold=off",
        "--changed-file",
        changed,
        "--root",
        &root(),
        "--format",
        "json",
    ]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_str(&stdout(&output)).unwrap()
}

fn selected(plan: &Value) -> Vec<String> {
    let mut specs: Vec<String> = plan["selected_tests"]
        .as_array()
        .unwrap()
        .iter()
        .map(|test| test["test_file"].as_str().unwrap().to_string())
        .collect();
    specs.sort();
    specs
}

fn warnings<'a>(plan: &'a Value, kind: &str) -> Vec<&'a Value> {
    plan["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|warning| warning["type"] == kind)
        .collect()
}

fn assert_both_specs(plan: &Value) {
    assert_eq!(selected(plan), ["e2e/idle.spec.ts", "e2e/names.spec.ts"]);
    assert!(warnings(plan, "playwright-backend-unreachable").is_empty());
    let found = warnings(plan, "playwright-navigation-unresolved");
    assert_eq!(found.len(), 1);
    assert_eq!(found[0]["file"], "e2e/unread.spec.ts");
    assert_eq!(found[0]["line"], 4);
}

#[test]
fn load_time_request_keeps_the_idle_page() {
    // `names.ts` sends `/v1/limits` while it loads. The idle page imports only
    // `ownIdle`, and loading the relay loads `names.ts`.
    assert_both_specs(&plan_changed("backend/limits.ts"));
    assert_both_specs(&plan_changed("web/http/names.ts"));
}

#[test]
fn a_backend_no_spec_reaches_still_warns_that_it_is_unreachable() {
    let plan = plan_changed("backend/orphan.ts");
    assert!(selected(&plan).is_empty());
    let found = warnings(&plan, "playwright-backend-unreachable");
    assert_eq!(found.len(), 1);
    assert_eq!(found[0]["file"], "backend/orphan.ts");
    assert!(warnings(&plan, "playwright-navigation-unresolved").is_empty());
}
