// no-mistakes-disable-file test-correspondence: CLI subprocess test exercises the compiled no-mistakes binary
use crate::common::{run, stdout};
use serde_json::{json, Value};
use std::path::Path;

fn plan(changed_file: &str) -> Value {
    plan_for("playwright-page-objects", ".no-mistakes.yml", changed_file)
}

fn plan_for(fixture: &str, config: &str, changed_file: &str) -> Value {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan")
        .join(fixture);
    let mut args = vec!["tests", "plan", "playwright", "--root"];
    args.extend([root.to_str().unwrap(), "--changed-file", changed_file]);
    if root.join(config).exists() {
        args.extend(["--config", config]);
    }
    args.push("--json");
    let output = run(&args);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_str(&stdout(&output)).unwrap()
}

fn selected(report: &Value) -> Vec<&str> {
    report["selected_tests"]
        .as_array()
        .unwrap()
        .iter()
        .map(|test| test["test_file"].as_str().unwrap())
        .collect()
}

#[test]
fn a_page_selects_only_the_specs_that_open_it() {
    for (page, spec) in [
        ("app/about/page.tsx", "e2e/about.spec.ts"),
        ("app/settings/page.tsx", "e2e/settings.spec.ts"),
        ("app/settings/billing/page.tsx", "e2e/billing.spec.ts"),
        ("app/inbox/page.tsx", "e2e/inbox.spec.ts"),
        ("app/reports/page.tsx", "e2e/reports.spec.ts"),
        ("app/invoices/page.tsx", "e2e/invoices.spec.ts"),
        ("app/help/page.tsx", "e2e/help.spec.ts"),
        ("app/pricing/page.tsx", "e2e/pricing.spec.ts"),
    ] {
        assert_eq!(selected(&plan(page)), [spec], "{page}");
    }
}

#[test]
fn the_layout_selects_every_spec_and_reports_the_one_it_cannot_link() {
    let report = plan("app/layout.tsx");
    // `testIgnore` leaves out e2e/ignored/settings.spec.ts.
    assert_eq!(
        selected(&report),
        [
            "e2e/about.spec.ts",
            "e2e/billing.spec.ts",
            "e2e/help.spec.ts",
            "e2e/inbox.spec.ts",
            "e2e/invoices.spec.ts",
            "e2e/pricing.spec.ts",
            "e2e/reports.spec.ts",
            "e2e/settings.spec.ts",
        ]
    );
    assert_eq!(
        report["warnings"],
        json!([{
            "type": "playwright-navigation-unresolved",
            "message": "Cannot read the whole URL passed to this `goto`, so the plan may be missing `e2e/start.spec.ts`. Pass a root-relative path as a string literal or a constant that static code defines.",
            "file": "e2e/support/navigation.ts",
            "line": 8,
        }])
    );
}

#[test]
fn an_unreadable_navigation_is_quiet_when_it_cannot_change_the_plan() {
    // No page uses the changed file.
    let report = plan("lib/unused.ts");
    assert_eq!(selected(&report), Vec::<&str>::new());
    assert_eq!(report["warnings"], json!([]));

    // The spec with the unreadable navigation is selected.
    let report = plan("e2e/support/navigation.ts");
    assert_eq!(
        selected(&report),
        ["e2e/reports.spec.ts", "e2e/start.spec.ts"]
    );
    assert_eq!(report["warnings"], json!([]));
}

#[test]
fn each_page_object_keeps_the_path_it_gives_its_base_class() {
    // One `app` fixture builds every page object.
    for (page, specs) in [
        ("app/settings/page.tsx", &["e2e/settings.spec.ts"][..]),
        ("app/billing/page.tsx", &["e2e/billing.spec.ts"]),
        ("app/terms/page.tsx", &["e2e/terms.spec.ts"]),
        ("app/privacy/page.tsx", &[]),
        // The `[id]` page is the only one that `/team/${id}` can open.
        ("app/team/[id]/page.tsx", &["e2e/team.spec.ts"]),
    ] {
        let report = plan_for("playwright-page-objects-paths", ".no-mistakes.yml", page);
        assert_eq!(selected(&report), specs, "{page}");
        assert_eq!(report["warnings"], json!([]), "{page}");
    }
}

#[test]
fn a_partly_unknown_path_warns_about_the_static_page_it_can_open() {
    let report = plan_for(
        "playwright-page-objects-paths",
        ".no-mistakes.yml",
        "app/settings/billing/page.tsx",
    );
    assert_eq!(selected(&report), Vec::<&str>::new());
    let warnings: Vec<_> = report["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|warning| (warning["file"].as_str().unwrap(), &warning["line"]))
        .collect();
    // `/settings/${tab}` in a page object and in a spec.
    assert_eq!(
        warnings,
        [
            ("e2e/support/pages.ts", &json!(23)),
            ("e2e/tab-in-spec.spec.ts", &json!(4)),
        ]
    );
}

#[test]
fn a_page_object_of_a_package_is_linked_like_a_goto_in_the_spec() {
    let fixture = "playwright-page-objects-scopes";
    // Each direct.spec.ts calls `goto('/private')` itself.
    let report = plan_for(
        fixture,
        ".no-mistakes.yml",
        "apps/admin/app/private/page.tsx",
    );
    assert_eq!(
        selected(&report),
        [
            "e2e/admin/direct.spec.ts",
            "e2e/admin/private.spec.ts",
            "e2e/web/direct.spec.ts",
            "e2e/web/private.spec.ts",
        ]
    );
}

#[test]
fn a_page_object_links_only_the_configured_specs_and_app() {
    let web = |page| {
        plan_for(
            "playwright-page-objects-scopes",
            "web-only.no-mistakes.yml",
            page,
        )
    };
    let report = web("apps/web/app/login/page.tsx");
    assert_eq!(selected(&report), ["e2e/web/login.spec.ts"]);
    assert_eq!(report["warnings"][0]["line"], 15, "{report}");

    let report = web("apps/admin/app/login/page.tsx");
    assert_eq!(selected(&report), Vec::<&str>::new());
    assert_eq!(report["warnings"], json!([]));
}

/// The specs a changed settings page selects, and how many files had their
/// navigations read to find them.
fn specs_and_files_read(config: &[&str]) -> (Vec<String>, Option<String>) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/playwright-page-objects-config");
    let mut args = vec!["tests", "plan", "playwright", "--root"];
    args.extend([root.to_str().unwrap(), "--json", "--verbose-timings"]);
    args.extend(["--changed-file", "app/settings/page.tsx"]);
    args.extend(config);
    let output = run(&args);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{stderr}");
    assert!(stderr.contains("[work] graph.builds: 1"), "{stderr}");
    let report: Value = serde_json::from_str(&stdout(&output)).unwrap();
    let specs = selected(&report).into_iter().map(str::to_string).collect();
    let read = stderr
        .lines()
        .find_map(|line| line.strip_prefix("[work] playwright.navigation_files: "));
    (specs, read.map(str::to_string))
}

#[test]
fn navigations_are_read_only_when_a_spec_can_open_a_page() {
    // Only the spec and the page object it uses are lowered on demand.
    let (specs, read) = specs_and_files_read(&[]);
    assert_eq!(specs, ["e2e/settings.spec.ts"]);
    assert_eq!(read.as_deref(), Some("2"));

    for case in ["no-specs", "no-included-specs", "no-pages"] {
        let config = format!("{case}.no-mistakes.yml");
        let read = specs_and_files_read(&["--config", &config]);
        assert_eq!(read, (Vec::new(), None), "{case}");
    }
}

#[test]
fn dependents_only_lowers_files_reachable_from_specs() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/playwright-page-objects");
    let output = run(&[
        "dependents",
        "--root",
        root.to_str().unwrap(),
        "app/settings/page.tsx",
        "--format",
        "json",
        "--verbose-timings",
    ]);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{stderr}");
    let report: Value = serde_json::from_str(&stdout(&output)).unwrap();
    let files: Vec<_> = report["files"]
        .as_array()
        .unwrap()
        .iter()
        .map(|file| file["path"].as_str().unwrap())
        .collect();
    assert_eq!(files, ["e2e/settings.spec.ts"]);
    let parse_files: usize = stderr
        .lines()
        .find_map(|line| line.strip_prefix("[work] parse.files: "))
        .unwrap()
        .parse()
        .unwrap();
    let nav_files: usize = stderr
        .lines()
        .find_map(|line| line.strip_prefix("[work] playwright.navigation_files: "))
        .unwrap()
        .parse()
        .unwrap();
    assert!(
        nav_files < parse_files,
        "expected on-demand lowering ({nav_files}) < parsed files ({parse_files})"
    );
}

#[test]
fn vitest_plan_with_integration_routes_skips_playwright_navigation_lowering() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/playwright/integration-route-coverage");
    let output = run(&[
        "tests",
        "plan",
        "vitest",
        "--root",
        root.to_str().unwrap(),
        "--changed-file",
        "web/app/healthz/page.tsx",
        "--json",
        "--verbose-timings",
    ]);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{stderr}");
    assert!(
        !stderr.contains("[work] playwright.navigation_files:"),
        "vitest integration route plan must not lower playwright navigations:\n{stderr}"
    );
    let report: Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert!(selected(&report).contains(&"integration/web.test.ts"));
}

#[test]
fn a_removed_route_selects_the_spec_whose_page_object_still_opens_it() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/playwright-page-objects-gaps");
    let diff = root.join("move-settings.diff");
    let mut args = vec!["tests", "plan", "playwright", "--root"];
    args.extend([root.to_str().unwrap(), "--diff", diff.to_str().unwrap()]);
    args.push("--json");
    let report: Value = serde_json::from_str(&stdout(&run(&args))).unwrap();
    assert_eq!(report["fallback_triggered"], false);
    // The home page shows the changed menu, so its spec is linked as before.
    assert_eq!(
        selected(&report),
        ["e2e/home.spec.ts", "e2e/settings.spec.ts"]
    );
}

#[test]
fn a_helper_that_does_not_parse_is_reported_with_the_spec_that_uses_it() {
    let report = plan_for(
        "playwright-page-objects-gaps",
        ".no-mistakes.yml",
        "app/home/page.tsx",
    );
    assert_eq!(selected(&report), ["e2e/home.spec.ts"]);
    assert_eq!(
        report["warnings"],
        json!([{
            "type": "playwright-navigation-unresolved",
            "message": "This file does not parse, so the pages it opens are not known and the plan may be missing `e2e/unfinished.spec.ts`. Fix the syntax error.",
            "file": "e2e/support/unfinished.ts",
        }])
    );
}

#[test]
fn a_dependency_rule_follows_a_page_object_unless_it_is_limited_to_imports() {
    let check = |config: &str| {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/test-plan/playwright-page-objects");
        let root = root.to_str().unwrap();
        let output = run(&[
            "check", "--root", root, "--config", config, "--format", "json",
        ]);
        let report: Value = serde_json::from_str(&stdout(&output)).unwrap();
        let findings = report["rules"].as_array().unwrap().clone();
        findings
            .iter()
            .map(|finding| finding["file"].as_str().unwrap().to_string())
            .collect::<Vec<_>>()
    };
    assert_eq!(check("boundary.no-mistakes.yml"), ["e2e/settings.spec.ts"]);
    assert_eq!(
        check("import-boundary.no-mistakes.yml"),
        Vec::<String>::new()
    );
}
