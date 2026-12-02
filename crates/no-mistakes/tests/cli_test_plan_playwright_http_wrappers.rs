use crate::common::{fixture, run, stdout};
use no_mistakes::config::v2::load_v2_config;
use no_mistakes::fetch::configured_http_client_helpers;
use serde_json::{json, Value};

fn report_in(fixture_name: &str, args: &[&str]) -> Value {
    let root = fixture(fixture_name);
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

fn report(args: &[&str]) -> Value {
    report_in("playwright-http-wrappers", args)
}

#[test]
fn selects_a_playwright_spec_from_a_service_reached_through_a_cached_client() {
    let config = load_v2_config(&fixture("playwright-http-wrappers"), None).unwrap();
    let helpers = configured_http_client_helpers(&config.tests.playwright.http_client_helpers);
    assert_eq!(helpers.len(), 1);
    assert_eq!(helpers[0].module, "./client");
    assert_eq!(helpers[0].export, "serverApi");
    assert_eq!(helpers[0].method, "get");
    assert_eq!(helpers[0].url_argument, 0);

    let plan = report(&[
        "tests",
        "plan",
        "playwright",
        "--changed-file",
        "backend/service.ts",
    ]);
    assert_eq!(plan["fallback_triggered"], false);
    assert_eq!(
        plan["groups"][0]["selected"],
        json!(["e2e/catalog.spec.ts"])
    );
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
    assert_eq!(
        plan["groups"][1]["selected"],
        json!(["e2e/catalog.spec.ts"])
    );
    insta::assert_snapshot!(
        "playwright_backend_unreachable",
        serde_json::to_string_pretty(&plan["warnings"]).unwrap()
    );

    let deletion = fixture("playwright-http-wrappers").join("delete-backend.diff");
    let with_deletion = report(&[
        "tests",
        "plan",
        "playwright",
        "--changed-file",
        "backend/update.ts",
        "--diff",
        deletion.to_str().unwrap(),
    ]);
    assert_eq!(
        with_deletion["changed_files"],
        json!(["backend/obsolete.ts", "backend/update.ts"])
    );
    assert_eq!(with_deletion["warnings"], plan["warnings"]);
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
    assert_eq!(
        plan["warnings"][0]["type"],
        "playwright-app-binding-ambiguous"
    );
    assert_eq!(plan["warnings"][0]["file"], "ambiguous.yml");
}

#[test]
fn single_segment_params_do_not_match_multi_segment_calls_and_native_fetch_is_excluded() {
    let matched_param = report_in(
        "playwright-http-wrappers-boundaries",
        &[
            "tests",
            "plan",
            "playwright",
            "--changed-file",
            "backend/user.ts",
        ],
    );
    assert_eq!(
        matched_param["groups"][0]["selected"],
        json!(["e2e/users.spec.ts"])
    );

    let matched_wildcard = report_in(
        "playwright-http-wrappers-boundaries",
        &[
            "tests",
            "plan",
            "playwright",
            "--changed-file",
            "backend/files.ts",
        ],
    );
    assert_eq!(
        matched_wildcard["groups"][0]["selected"],
        json!(["e2e/users.spec.ts"])
    );

    let unmatched_extra_segment = report_in(
        "playwright-http-wrappers-boundaries",
        &[
            "tests",
            "plan",
            "playwright",
            "--changed-file",
            "backend/item.ts",
        ],
    );
    assert_eq!(unmatched_extra_segment["groups"][0]["selected"], json!([]));
    assert!(unmatched_extra_segment["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .any(
            |warning| warning["type"] == "playwright-backend-unreachable"
                && warning["file"] == "backend/item.ts"
        ));

    let http_deps = report_in(
        "playwright-http-wrappers-boundaries",
        &[
            "dependencies",
            "--relationship",
            "http",
            "web/http/users.ts",
        ],
    );
    let http_targets: Vec<_> = http_deps["files"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| entry["path"].as_str().unwrap())
        .collect();
    assert_eq!(http_targets, vec!["backend/files.ts", "backend/user.ts"]);
}

#[test]
fn warns_about_skipped_helpers_and_unreachable_changes_with_a_rootless_server() {
    let plan_with_jobs = |jobs| {
        report_in(
            "playwright-http-wrappers-skipped",
            &[
                "tests",
                "plan",
                "playwright",
                "--changed-file",
                "backend/users.ts",
                "--changed-file",
                "backend/unlinked.ts",
                "--jobs",
                jobs,
            ],
        )
    };
    let plan = plan_with_jobs("1");
    let parallel = plan_with_jobs("2");

    assert_eq!(plan["fallback_triggered"], false);
    assert_eq!(plan["groups"][0]["selected"], json!(["e2e/static.spec.ts"]));
    assert_eq!(plan["groups"][0]["remaining"], 1);
    assert_eq!(plan["warnings"], parallel["warnings"]);
    insta::assert_snapshot!(
        "playwright_http_helper_skipped",
        serde_json::to_string_pretty(&plan["warnings"]).unwrap()
    );
}
