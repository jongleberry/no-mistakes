use crate::common::{fixture, run, stdout};
use serde_json::Value;

fn root() -> String {
    fixture("export-name-relay-warnings")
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

fn path_of(plan: &Value, spec: &str) -> Vec<String> {
    plan["selected_tests"]
        .as_array()
        .unwrap()
        .iter()
        .find(|test| test["test_file"] == spec)
        .unwrap()["reasons"][0]["path"]
        .as_array()
        .unwrap()
        .iter()
        .map(|node| node.as_str().unwrap().to_string())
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

fn assert_unread_goto(plan: &Value) {
    let found = warnings(plan, "playwright-navigation-unresolved");
    assert_eq!(found.len(), 1);
    assert_eq!(found[0]["file"], "e2e/unread.spec.ts");
    assert_eq!(found[0]["line"], 4);
    let message = found[0]["message"].as_str().unwrap();
    assert!(message.contains("`e2e/unread.spec.ts`"), "{message}");
}

fn assert_no_unreachable(plan: &Value) {
    assert!(
        warnings(plan, "playwright-backend-unreachable").is_empty(),
        "a selected spec reaches the change: {}",
        plan["warnings"]
    );
}

#[test]
fn reexported_metadata_selects_its_spec_without_an_unreachable_warning() {
    // The page is the relay: `export { generateMetadata } from`. The unread
    // spec is the twin that must still name the goto.
    let plan = plan_changed("backend/meta.ts");
    assert_eq!(selected(&plan), ["e2e/meta.spec.ts"]);
    let path = path_of(&plan, "e2e/meta.spec.ts");
    assert!(path
        .iter()
        .any(|node| node == "web/http/meta.ts#generateMetadata"));
    assert!(path
        .iter()
        .any(|node| node == "web/app/meta/page.tsx#generateMetadata"));
    assert_no_unreachable(&plan);
    assert_unread_goto(&plan);
}

#[test]
fn namespace_import_of_a_relay_selects_its_spec_without_an_unreachable_warning() {
    // `import * as` cannot name `loadNames`. The same unread spec is the twin.
    let plan = plan_changed("backend/names.ts");
    assert_eq!(selected(&plan), ["e2e/names.spec.ts"]);
    let path = path_of(&plan, "e2e/names.spec.ts");
    assert!(path
        .iter()
        .any(|node| node == "web/http/relay.ts#loadNames"));
    assert_no_unreachable(&plan);
    assert_unread_goto(&plan);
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
