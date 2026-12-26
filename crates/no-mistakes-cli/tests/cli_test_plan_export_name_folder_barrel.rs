use crate::common::{fixture, run, stdout};
use serde_json::Value;

fn root() -> String {
    fixture("export-name-folder-barrel")
        .to_str()
        .unwrap()
        .to_string()
}

fn plan_changed(changed: &str) -> Value {
    let output = run(&[
        "tests",
        "plan",
        "playwright",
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
    plan["selected_tests"]
        .as_array()
        .unwrap()
        .iter()
        .map(|test| test["test_file"].as_str().unwrap().to_string())
        .collect()
}

fn warnings<'a>(plan: &'a Value, kind: &str) -> Vec<&'a Value> {
    plan["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|warning| warning["type"] == kind)
        .collect()
}

#[test]
fn folder_barrel_reaches_the_mixed_module_without_an_unreachable_warning() {
    // The page imports `loadNames` through `web/http/index.ts`. `relay.ts`
    // also calls `/v1/profile`. The spec is selected, so the plan must not
    // say the backend is unreachable. The unread goto still warns.
    let plan = plan_changed("backend/profile.ts");
    assert_eq!(selected(&plan), ["e2e/names.spec.ts"]);
    assert!(warnings(&plan, "playwright-backend-unreachable").is_empty());
    let found = warnings(&plan, "playwright-navigation-unresolved");
    assert_eq!(found.len(), 1);
    assert_eq!(found[0]["file"], "e2e/unread.spec.ts");
    assert_eq!(found[0]["line"], 4);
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
