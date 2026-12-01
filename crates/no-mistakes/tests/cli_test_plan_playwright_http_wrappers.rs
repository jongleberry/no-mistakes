use crate::common::{fixture, run, stdout};
use serde_json::{json, Value};

fn report(args: &[&str]) -> Value {
    let root = fixture("playwright-http-wrappers");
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

#[test]
fn selects_a_playwright_spec_from_a_service_reached_through_a_cached_client() {
    let plan = report(&[
        "tests",
        "plan",
        "playwright",
        "--changed-file",
        "backend/service.ts",
    ]);
    assert_eq!(plan["fallback_triggered"], false);
    assert_eq!(plan["groups"][0]["selected"], json!(["e2e/catalog.spec.ts"]));
    assert_eq!(
        plan["selected_tests"][0]["reasons"],
        json!([{
            "changed_file": "backend/service.ts",
            "path": [
                "backend/service.ts",
                "backend/catalog.ts",
                "web/http/catalog.ts",
                "web/app/catalog/page.tsx",
                "e2e/catalog.spec.ts",
            ],
            "via": ["dependency", "http", "dependency", "route"],
        }])
    );
    assert_eq!(plan["warnings"][0]["type"], "http-call");
    assert_eq!(plan["warnings"].as_array().unwrap().len(), 1);
}

#[test]
fn warns_when_sampling_is_the_only_selection_for_a_backend_change() {
    let plan = report(&[
        "tests",
        "plan",
        "playwright",
        "--changed-file",
        "backend/update.ts",
    ]);
    assert_eq!(plan["fallback_triggered"], false);
    assert_eq!(plan["groups"][0]["selected"], json!([]));
    assert_eq!(plan["groups"][1]["selected"], json!(["e2e/catalog.spec.ts"]));
    insta::assert_snapshot!(
        "playwright_backend_unreachable",
        serde_json::to_string_pretty(&plan["warnings"]).unwrap()
    );
}

#[test]
fn fetches_reports_the_configured_client_under_react_cache() {
    let result = report(&["fetches", "/catalog"]);
    let calls = result["routes"][0]["apiCalls"].as_array().unwrap();
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0]["method"], "GET");
    assert_eq!(calls[0]["path"], "/api/catalog?sort=title");
    assert_eq!(calls[0]["file"], "web/http/catalog.ts");
    assert_eq!(calls[0]["cacheKind"], "react-cache");
}

#[test]
fn warns_when_a_playwright_project_has_multiple_unbound_apps() {
    let plan = report(&[
        "tests",
        "plan",
        "playwright",
        "--config",
        "ambiguous.yml",
        "--changed-file",
        "web/app/catalog/page.tsx",
    ]);
    assert_eq!(plan["fallback_triggered"], false);
    assert_eq!(plan["warnings"][0]["type"], "playwright-app-binding-ambiguous");
    assert_eq!(plan["warnings"][0]["file"], "ambiguous.yml");
}
