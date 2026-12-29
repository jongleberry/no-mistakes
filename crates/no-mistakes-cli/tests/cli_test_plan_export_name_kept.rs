use crate::common::{fixture, run, stdout};
use serde_json::Value;

fn plan(name: &str, framework: &str, changed: &str) -> Value {
    let root = fixture(name).to_str().unwrap().to_string();
    let output = run(&[
        "tests",
        "plan",
        "--full-suite-threshold=off",
        framework,
        "--changed-file",
        changed,
        "--root",
        &root,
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
fn vitest_keeps_a_test_of_another_export_when_no_file_is_a_barrel() {
    // `my.ts` re-exports the helper call and also defines `updateProfile`.
    // Nothing in the repository is only a re-export, so a Vitest plan must
    // keep the whole file. Loading `my.ts` still loads `categories.ts`.
    let plan = plan(
        "export-name-vitest-mixed",
        "vitest",
        "web/http/categories.ts",
    );
    assert_eq!(selected(&plan), ["tests/profile.test.ts"], "{plan}");
}

#[test]
fn reexport_only_page_warns_without_http_client_helpers() {
    // The page is only `export { default } from "./view"`. No helper list is
    // set. An unread `goto` can open that page, and a change to `view` warns.
    let plan = plan(
        "export-name-reexport-page",
        "playwright",
        "web/app/item/view.tsx",
    );
    assert!(selected(&plan).is_empty(), "{plan}");
    let found = warnings(&plan, "playwright-navigation-unresolved");
    assert_eq!(found.len(), 1, "{plan}");
    assert_eq!(found[0]["file"], "e2e/unread.spec.ts");
    assert_eq!(found[0]["line"], 4);
}
