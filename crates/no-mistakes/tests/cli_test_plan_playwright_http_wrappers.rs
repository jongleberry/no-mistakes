use crate::common::{fixture, run, stdout};
use crate::saved_fixture::materialize_path;
use no_mistakes::config::v2::load_v2_config;
use no_mistakes::fetch::configured_http_client_helpers;
use serde_json::{json, Value};
use std::path::Path;

fn report_in(fixture_name: &str, args: &[&str]) -> Value {
    report_at(&fixture(fixture_name), args)
}

fn report_at(root: &Path, args: &[&str]) -> Value {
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
fn deleting_a_reached_backend_file_does_not_warn_it_is_unreachable() {
    let fixture = materialize_path(&fixture("playwright-http-wrappers"));
    let root = fixture.path();
    let backend = "backend/service.ts";
    let before = report_at(
        root,
        &["tests", "plan", "playwright", "--changed-file", backend],
    );
    assert_eq!(
        before["groups"][0]["selected"],
        json!(["e2e/catalog.spec.ts"])
    );

    std::fs::remove_file(root.join(backend)).unwrap();
    let deletion = root.join("delete-service.diff");
    let after = report_at(
        root,
        &[
            "tests",
            "plan",
            "playwright",
            "--diff",
            deletion.to_str().unwrap(),
        ],
    );
    assert_eq!(after["changed_files"], json!([backend]));
    assert_eq!(after["fallback_triggered"], false);
    insta::assert_snapshot!(
        "playwright_deleted_backend_warnings",
        serde_json::to_string_pretty(&after["warnings"]).unwrap()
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
    assert_eq!(
        plan["groups"][0]["selected"],
        json!(["e2e/dynamic.spec.ts", "e2e/static.spec.ts"])
    );
    assert_eq!(plan["groups"][0]["remaining"], 0);
    assert_eq!(plan["warnings"], parallel["warnings"]);
    insta::assert_snapshot!(
        "playwright_http_helper_skipped",
        serde_json::to_string_pretty(&plan["warnings"]).unwrap()
    );
}

#[test]
fn indexes_optional_and_repeating_route_parameters_for_playwright() {
    let fixture = "playwright-http-wrappers-boundaries";
    let sources = [
        "web/http/no-segments.ts",
        "web/http/one-segment.ts",
        "web/http/multiple-segments.ts",
    ];
    let edges = sources.map(|source| {
        let report = report_in(fixture, &["dependencies", "--relationship", "http", source]);
        let targets: Vec<_> = report["files"]
            .as_array()
            .unwrap()
            .iter()
            .map(|entry| entry["path"].as_str().unwrap())
            .collect();
        json!({ "source": source, "handlers": targets })
    });
    insta::assert_snapshot!(
        "playwright_http_route_parameters",
        serde_json::to_string_pretty(&edges).unwrap()
    );

    let plan = report_in(
        fixture,
        &[
            "tests",
            "plan",
            "playwright",
            "--changed-file",
            "backend/optional-prefix.ts",
            "--changed-file",
            "backend/optional.ts",
            "--changed-file",
            "backend/plus.ts",
            "--changed-file",
            "backend/star.ts",
        ],
    );
    assert_eq!(plan["fallback_triggered"], false);
    assert_eq!(plan["groups"][0]["selected"], json!(["e2e/users.spec.ts"]));
    let reasons = plan["selected_tests"][0]["reasons"].as_array().unwrap();
    let changed_files: Vec<_> = reasons
        .iter()
        .map(|reason| &reason["changed_file"])
        .collect();
    assert_eq!(
        changed_files,
        vec![
            "backend/optional-prefix.ts",
            "backend/optional.ts",
            "backend/plus.ts",
            "backend/star.ts"
        ]
    );
}

#[test]
fn skips_playwright_backend_unreachable_for_non_runtime_and_deleted_files() {
    let plan = report_in(
        "playwright-backend-unreachable-filter",
        &[
            "tests",
            "plan",
            "playwright",
            "--changed-file",
            "backend/AGENTS.md",
            "--changed-file",
            "backend/migrations/001.sql",
            "--changed-file",
            "backend/test-helpers/seed.ts",
            "--changed-file",
            "backend/src/foo.test.ts",
            "--changed-file",
            "backend/src/types.d.ts",
            "--changed-file",
            "backend/src/vitest.setup.ts",
            "--changed-file",
            "backend/src/deleted.ts",
            "--changed-file",
            "backend/src/unreached.ts",
        ],
    );
    let warnings = plan["warnings"].as_array().unwrap();
    let unreachable: Vec<_> = warnings
        .iter()
        .filter(|warning| warning["type"] == "playwright-backend-unreachable")
        .collect();
    assert_eq!(unreachable.len(), 1);
    assert_eq!(unreachable[0]["file"], "backend/src/unreached.ts");
}

#[test]
fn skips_playwright_backend_unreachable_for_server_project_exclude_and_include() {
    let excluded_only = report_in(
        "playwright-backend-unreachable-scope",
        &[
            "tests",
            "plan",
            "playwright",
            "--changed-file",
            "backend/scripts/backfill.mts",
            "--changed-file",
            "backend/workers/email.ts",
        ],
    );
    assert_eq!(excluded_only["warnings"], json!([]));

    let with_exclude = report_in(
        "playwright-backend-unreachable-scope",
        &[
            "tests",
            "plan",
            "playwright",
            "--changed-file",
            "backend/scripts/backfill.mts",
            "--changed-file",
            "backend/workers/email.ts",
            "--changed-file",
            "backend/routes/billing.ts",
        ],
    );
    insta::assert_snapshot!(
        "playwright_backend_unreachable_project_exclude",
        serde_json::to_string_pretty(&with_exclude).unwrap()
    );

    let with_include = report_in(
        "playwright-backend-unreachable-scope",
        &[
            "tests",
            "plan",
            "playwright",
            "--config",
            "include-only.yml",
            "--changed-file",
            "backend/scripts/backfill.mts",
            "--changed-file",
            "backend/workers/email.ts",
            "--changed-file",
            "backend/routes/billing.ts",
        ],
    );
    insta::assert_snapshot!(
        "playwright_backend_unreachable_project_include",
        serde_json::to_string_pretty(&with_include).unwrap()
    );
}

fn plan_changed(fixture_name: &str, changed: &str) -> Value {
    report_in(
        fixture_name,
        &["tests", "plan", "playwright", "--changed-file", changed],
    )
}

#[test]
fn traces_barrel_imports_by_used_export() {
    let orders = plan_changed("playwright-http-wrappers-barrel", "backend/orders.ts");
    let users = plan_changed("playwright-http-wrappers-barrel", "backend/users.ts");
    let billing = plan_changed("playwright-http-wrappers-barrel", "backend/billing.ts");
    let orphan = plan_changed("playwright-http-wrappers-barrel", "backend/orphan.ts");

    assert_eq!(
        orders["groups"][0]["selected"],
        json!(["e2e/orders.spec.ts"])
    );
    assert_eq!(
        orders["groups"][1]["selected"],
        json!(["e2e/orders-direct.spec.ts"])
    );
    assert_eq!(users["groups"][0]["selected"], json!(["e2e/users.spec.ts"]));
    assert_eq!(users["groups"][1]["selected"], json!([]));
    assert_eq!(
        billing["groups"][0]["selected"],
        json!(["e2e/billing.spec.ts"])
    );
    assert_eq!(orphan["groups"][0]["selected"], json!([]));
    assert_eq!(orphan["groups"][1]["selected"], json!([]));
    assert!(
        orphan["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|w| w["type"] == "playwright-backend-unreachable"
                && w["file"] == "backend/orphan.ts")
    );

    let snapshot =
        json!({ "orders": orders, "users": users, "billing": billing, "orphan": orphan });
    insta::assert_snapshot!(
        "playwright_http_barrel_by_export",
        serde_json::to_string_pretty(&snapshot).unwrap()
    );
}

#[test]
fn matches_template_literal_and_const_helper_urls_and_skips_unprefixed() {
    let orders = plan_changed(
        "playwright-http-wrappers-template-urls",
        "backend/orders.ts",
    );
    let catalog = plan_changed(
        "playwright-http-wrappers-template-urls",
        "backend/catalog.ts",
    );
    let unlinked = plan_changed(
        "playwright-http-wrappers-template-urls",
        "backend/unlinked.ts",
    );

    assert_eq!(
        orders["groups"][0]["selected"],
        json!(["e2e/orders.spec.ts"])
    );
    assert_eq!(
        catalog["groups"][0]["selected"],
        json!(["e2e/catalog.spec.ts"])
    );
    assert_eq!(unlinked["groups"][0]["selected"], json!([]));

    let snapshot = json!({ "orders": orders, "catalog": catalog, "unlinked": unlinked });
    insta::assert_snapshot!(
        "playwright_http_template_and_const_urls",
        serde_json::to_string_pretty(&snapshot).unwrap()
    );
}
