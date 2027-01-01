// no-mistakes-disable-file test-correspondence: CLI subprocess test exercises the compiled no-mistakes binary
use crate::common::{fixture, run, stdout};
use serde_json::{json, Value};

const PAGE_OBJECTS: &str = "playwright-unread-page-objects";
const OTHER_SITES: &str = "playwright-unread-external-sites";
const TWO_APPS: &str = "playwright-unread-two-apps";

fn report(name: &str, config: &str, args: &[&str]) -> Value {
    let root = fixture(name);
    let mut full = args.to_vec();
    full.extend(["--root", root.to_str().unwrap(), "--config", config]);
    full.push("--json");
    let output = run(&full);
    serde_json::from_str(&stdout(&output)).unwrap_or_else(|error| panic!("{error}: {output:?}"))
}

fn plan(name: &str, config: &str, changed_file: &str) -> Value {
    let args = ["tests", "plan", "playwright", "--full-suite-threshold=off", "--changed-file"];
    report(name, config, &[args.as_slice(), &[changed_file]].concat())
}

fn check(name: &str, config: &str, args: &[&str]) -> Value {
    report(name, config, &[&["playwright", "check"], args].concat())
}

fn selected(plan: &Value) -> Vec<&str> {
    let tests = plan["selected_tests"].as_array().unwrap().iter();
    tests
        .map(|test| test["test_file"].as_str().unwrap())
        .collect()
}

pub(crate) fn assert_standalone_location(report: &Value, warning: &Value) {
    let file = warning["file"].as_str().unwrap();
    let line = warning["line"].as_u64().unwrap();
    let location = format!(" in `{file}` at line {line}");
    let message = warning["message"].as_str().unwrap();
    let standalone = message.replacen(" cannot be read", &format!("{location} cannot be read"), 1);
    assert_eq!(report["browserSettingWarnings"], json!([standalone]));
}

fn lost_url(spec: &str, usage: &str, others: &str) -> Value {
    json!([{
        "type": "playwright-browser-setting-unreadable",
        "message": format!("`baseURL` cannot be read statically. Spec `e2e/{spec}.spec.ts` uses {usage}, whose path is a known route, but the URL matches nothing without `baseURL`.{others} Coverage and test plans can miss these tests. Use a literal value, or open the path without the origin."),
        "file": "playwright.config.ts",
        "line": 5,
    }])
}

#[test]
fn a_plan_names_the_spec_that_a_page_object_fixture_or_helper_leaves_out() {
    for (spec, page, usage) in [
        (
            "page-object",
            "app/cart/page.tsx",
            "`http://localhost:3000/cart` in `e2e/pages/cart-page.ts` at line 7",
        ),
        (
            "fixture",
            "app/help/page.tsx",
            "`http://localhost:3000/help` in `e2e/support/fixtures.ts` at line 5",
        ),
        (
            "helper",
            "app/orders/page.tsx",
            "`http://localhost:3000/orders` in `e2e/support/open.ts` at line 4",
        ),
        // The unknown part can be `billing`.
        (
            "partial",
            "app/settings/billing/page.tsx",
            "`http://localhost:3000/settings/${}` in `e2e/support/open.ts` at line 8",
        ),
    ] {
        let plan = plan(PAGE_OBJECTS, &format!("{spec}.no-mistakes.yml"), page);
        assert_eq!(selected(&plan), Vec::<&str>::new(), "{plan}");
        assert_eq!(plan["warnings"], lost_url(spec, usage, ""), "{plan}");
    }
}

#[test]
fn one_warning_names_every_spec_that_is_left_out() {
    let plan = plan(PAGE_OBJECTS, ".no-mistakes.yml", "app/cart/page.tsx");
    let usage = "`http://localhost:3000/help` in `e2e/support/fixtures.ts` at line 5";
    let others = " Also affected: `e2e/helper.spec.ts`, `e2e/page-object.spec.ts`, `e2e/partial.spec.ts`.";
    assert_eq!(plan["warnings"], lost_url("fixture", usage, others));
}

#[test]
fn a_moved_page_selects_the_spec_that_still_opens_its_old_url() {
    let diff = fixture(PAGE_OBJECTS).join("move-bag.diff");
    let args = ["tests", "plan", "playwright", "--diff"];
    let args = [args.as_slice(), &[diff.to_str().unwrap()]].concat();
    let plan = report(PAGE_OBJECTS, ".no-mistakes.yml", &args);
    assert_eq!(selected(&plan), ["e2e/moved.spec.ts"], "{plan}");
    assert_eq!(plan["fallback_triggered"], false, "{plan}");
}

#[test]
fn a_spec_that_checks_another_site_gives_no_warning() {
    // `/`, `/login` and `/:slug` accept the path of every other site here.
    let plan = plan(OTHER_SITES, ".no-mistakes.yml", "app/login/page.tsx");
    assert_eq!(selected(&plan), ["e2e/external/links.spec.ts"]);
    assert_eq!(plan["warnings"], json!([]), "{plan}");

    let report = check(OTHER_SITES, ".no-mistakes.yml", &[]);
    assert_eq!(report.get("browserSettingWarnings"), None, "{report}");
    assert_eq!(report["summary"]["coveredRoutes"], 3, "{report}");

    // A helper that opens the documentation site.
    let plan = self::plan(PAGE_OBJECTS, "docs.no-mistakes.yml", "app/help/page.tsx");
    assert_eq!(plan["warnings"], json!([]), "{plan}");
}

#[test]
fn an_origin_that_the_config_spells_out_is_the_app() {
    let config = "deployed.no-mistakes.yml";
    let plan = plan(OTHER_SITES, config, "app/login/page.tsx");
    let warnings = plan["warnings"].as_array().unwrap();
    assert_eq!(warnings.len(), 1, "{plan}");
    let message = warnings[0]["message"].as_str().unwrap();
    // The spec also checks https://docs.example.com/, which is not named.
    assert!(
        message.contains("`https://shop.example.com/login` at line 6"),
        "{plan}"
    );
    assert!(!message.contains("Also affected"), "{plan}");

    let report = check(OTHER_SITES, config, &[]);
    assert_standalone_location(&report, &warnings[0]);
}

#[test]
fn a_call_that_another_app_answers_gives_no_warning() {
    let page = "apps/shop/app/cart/page.tsx";
    let bound = plan(TWO_APPS, ".no-mistakes.yml", page);
    assert_eq!(selected(&bound), ["e2e/shop/cart.spec.ts"]);
    assert_eq!(bound["warnings"].as_array().unwrap().len(), 1, "{bound}");
    assert_eq!(bound["warnings"][0]["type"], "playwright-storage-state-unresolved");

    let unbound = plan(TWO_APPS, "unbound.no-mistakes.yml", page);
    assert_eq!(selected(&unbound), ["e2e/shop/cart.spec.ts"]);
    let warnings = unbound["warnings"].as_array().unwrap();
    assert_eq!(warnings.len(), 2, "{unbound}");
    assert_eq!(warnings[1]["type"], "playwright-storage-state-unresolved");
    assert_eq!(warnings[0]["type"], "playwright-app-binding-ambiguous");

    // `--app` reads the specs of both apps, but only the selectors of one.
    let report = check(TWO_APPS, "unbound.no-mistakes.yml", &["--app", "admin"]);
    assert_eq!(report.get("browserSettingWarnings"), None, "{report}");
}

#[test]
fn a_call_that_no_app_answers_is_named_behind_one_that_an_app_answers() {
    let config = "lost.no-mistakes.yml";
    let plan = plan(TWO_APPS, config, "apps/shop/app/cart/page.tsx");
    let warnings = plan["warnings"].as_array().unwrap();
    assert_eq!(warnings.len(), 2, "{plan}");
    assert_eq!(warnings[1]["type"], "playwright-storage-state-unresolved");
    let message = warnings[0]["message"].as_str().unwrap();
    let call = "Spec `e2e/lost/cart.spec.ts` calls `getByTestId(receipt)` at line 6, which matches no selector in the app. Coverage";
    assert!(message.contains(call), "{plan}");

    let report = check(TWO_APPS, config, &["--project", "shop"]);
    assert_standalone_location(&report, &warnings[0]);
}
