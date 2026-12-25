use crate::common::{fixture, run, stdout};
use serde_json::Value;

fn root() -> String {
    fixture("export-name-member-call")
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
    let mut specs: Vec<String> = plan["selected_tests"]
        .as_array()
        .unwrap()
        .iter()
        .map(|test| test["test_file"].as_str().unwrap().to_string())
        .collect();
    specs.sort();
    specs
}

#[test]
fn member_call_keeps_the_page_that_imports_another_export() {
    // The totals page imports `useTotals` only. Loading the module still
    // runs `store.subscribe`, so the sync route keeps that spec.
    let plan = plan_changed("backend/sync.ts");
    assert_eq!(selected(&plan), ["e2e/totals.spec.ts"]);
}

#[test]
fn identifier_wrapper_still_names_the_export() {
    // The local `cache` returns its argument without calling it, so `getNews`
    // still names the export. The digest page imports the other export and
    // stays out.
    let plan = plan_changed("backend/news.ts");
    assert_eq!(selected(&plan), ["e2e/news.spec.ts"]);
}
