use crate::common::{fixture, run, stdout};
use serde_json::{json, Value};

fn plan_changed(changed: &str) -> Value {
    let root = fixture("playwright-http-export-precision");
    let output = run(&[
        "tests",
        "plan",
        "playwright",
        "--changed-file",
        changed,
        "--root",
        root.to_str().unwrap(),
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

fn warning_types(plan: &Value) -> Vec<String> {
    plan["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|warning| warning["type"].as_str().unwrap().to_string())
        .collect()
}

#[test]
fn http_call_selects_only_importers_of_the_linked_export() {
    let plan = plan_changed("backend/account.ts");
    // `getPreferences` never reaches the backend route: its direct importer and
    // the importer through the pure barrel stay out.
    assert_eq!(
        selected(&plan),
        [
            "e2e/account.spec.ts",
            "e2e/barrel-account.spec.ts",
            "e2e/dynamic.spec.ts",
            "e2e/namespace.spec.ts",
            "e2e/relay.spec.ts",
        ]
    );
    let reason_path = |spec: &str| {
        plan["selected_tests"]
            .as_array()
            .unwrap()
            .iter()
            .find(|test| test["test_file"] == spec)
            .unwrap()["reasons"][0]["path"]
            .clone()
    };
    assert_eq!(
        reason_path("e2e/account.spec.ts"),
        json!([
            "backend/account.ts",
            "web/http/account.ts#getAccount",
            "web/components/AccountCard.tsx",
            "web/app/account/page.tsx",
            "e2e/account.spec.ts",
        ])
    );
    let warnings = warning_types(&plan);
    assert!(!warnings.contains(&"playwright-backend-unreachable".to_string()));
    assert_eq!(plan["warnings"][1]["file"], "web/http/account.ts");
}

#[test]
fn exported_arrow_function_owns_its_http_call() {
    assert_eq!(
        selected(&plan_changed("backend/totals.ts")),
        ["e2e/totals.spec.ts"]
    );
}

#[test]
fn namespace_member_does_not_borrow_a_top_level_export_name() {
    let specs = selected(&plan_changed("backend/ns.ts"));
    assert!(specs.contains(&"e2e/ns-load.spec.ts".to_string()));
}

#[test]
fn unanalyzable_importers_stay_selected() {
    let selected = selected(&plan_changed("backend/account.ts"));
    for spec in [
        "e2e/namespace.spec.ts",
        "e2e/dynamic.spec.ts",
        "e2e/relay.spec.ts",
    ] {
        assert!(selected.contains(&spec.to_string()), "{spec} dropped");
    }
}

#[test]
fn helper_referenced_by_a_sibling_export_keeps_the_whole_module() {
    assert_eq!(
        selected(&plan_changed("backend/chain.ts")),
        ["e2e/chain-base.spec.ts", "e2e/chain-wrapper.spec.ts"]
    );
}

#[test]
fn changing_the_client_module_selects_every_importer() {
    let plan = plan_changed("web/http/account.ts");
    let specs = selected(&plan);
    assert!(specs.contains(&"e2e/preferences.spec.ts".to_string()));
    assert!(specs.contains(&"e2e/barrel-preferences.spec.ts".to_string()));
}
