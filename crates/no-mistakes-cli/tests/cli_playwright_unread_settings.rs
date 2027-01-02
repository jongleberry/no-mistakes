// no-mistakes-disable-file test-correspondence: CLI subprocess test exercises the compiled no-mistakes binary
use crate::common::{fixture, run, stdout};
use serde_json::{json, Value};

#[path = "cli_playwright_unread_settings/intercepted_routes.rs"]
mod intercepted_routes;

#[test]
fn intercepted_photo_is_reached_by_link_but_not_a_direct_visit() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/playwright/intercept-depth");
    let run_json = |args: &[&str]| {
        let mut args = args.to_vec();
        args.extend(["--root", root.to_str().unwrap(), "--config", "routes.yml"]);
        let output = run(&args);
        serde_json::from_str::<serde_json::Value>(&stdout(&output)).unwrap()
    };
    let report = run_json(&["playwright", "check", "--json"]);
    let routes = report["routes"].as_array().unwrap();
    let modal = "app/feed/@modal/(..)photo/[id]/page.tsx";
    let slot = routes.iter().find(|route| route["file"] == modal).unwrap();
    assert_eq!(slot["route"], "/photo/:id");
    assert_eq!(slot["covered"], false);
    assert!(routes
        .iter()
        .any(|route| route["file"] == "app/photo/[id]/page.tsx" && route["covered"] == true));
    let plan = run_json(&[
        "tests",
        "plan",
        "playwright",
        "--changed-file",
        modal,
        "--format",
        "json",
    ]);
    let tests = plan["selected_tests"].as_array().unwrap();
    assert!(
        tests
            .iter()
            .any(|test| test["test_file"] == "specs/navigation.spec.ts"),
        "{plan}"
    );
    assert!(
        !tests
            .iter()
            .any(|test| test["test_file"] == "specs/photo.spec.ts"),
        "{plan}"
    );
}

#[test]
fn intercepted_route_message_names_clearing_options_without_silencing_canonical() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/playwright/intercept-clear");
    for (config, expected) in [
        (
            ".no-mistakes.yml",
            vec!["app/feed/@modal/(..)note/[id]/page.tsx", "app/item/[id]/page.tsx"],
        ),
        ("ignore-unanalyzable.yml", vec!["app/item/[id]/page.tsx"]),
        ("exclude-modal.yml", vec!["app/item/[id]/page.tsx"]),
    ] {
        let output = run(&[
            "check",
            "--root",
            root.to_str().unwrap(),
            "--config",
            config,
            "--format",
            "json",
        ]);
        assert_eq!(output.status.code(), Some(1), "{config}");
        let report: Value = serde_json::from_str(&stdout(&output)).unwrap();
        let rules = report["rules"].as_array().unwrap();
        let files: Vec<_> = rules.iter().map(|r| r["file"].as_str().unwrap()).collect();
        assert_eq!(files, expected, "{config}: {report:#?}");
        if config == ".no-mistakes.yml" {
            let msg = rules[0]["message"].as_str().unwrap();
            assert!(msg.contains("no-mistakes-disable-file playwright-coverage"), "{msg}");
            assert!(!msg.contains("Test a client-side link"), "{msg}");
        }
    }
    let standalone = run(&["playwright", "check", "--root", root.to_str().unwrap(), "--json"]);
    assert_eq!(standalone.status.code(), Some(1));
    let report: Value = serde_json::from_str(&stdout(&standalone)).unwrap();
    let warnings = report["warnings"].as_array().unwrap();
    assert_eq!(warnings.len(), 2, "{report:#?}");
    for warning in warnings {
        let warning = warning.as_str().unwrap();
        assert!(warning.contains("no suppression flag"), "{warning}");
        assert!(warning.contains("playwright-coverage"), "{warning}");
    }
}

const LOST_BASE_URL: &str = "`baseURL` in `playwright.lost.config.ts` at line 6 cannot be read statically. Spec `e2e/lost/cart.spec.ts` uses `http://localhost:3000/cart?step=2` at line 4, whose path is a known route, but the URL matches nothing without `baseURL`. Also affected: `e2e/lost/help.spec.ts`. Coverage and test plans can miss these tests. Use a literal value, or open the path without the origin.";
const LOST_ATTRIBUTE: &str = "`testIdAttribute` in `playwright.lost.config.ts` at line 7 cannot be read statically. Spec `e2e/lost/help.spec.ts` calls `getByTestId(contact)` at line 5, which matches no selector in the app. Coverage and test plans can miss these tests. Use a literal value, or set `tests.playwright.testIdAttribute` in the no-mistakes config.";

fn plan_message(message: &str, line: u32) -> String {
    message.replace(&format!(" in `playwright.lost.config.ts` at line {line}"), "")
}

/// Every run must exit 0: the warning never fails a command.
fn output(config: &str, args: &[&str]) -> String {
    let root = fixture("playwright-unread-browser-settings");
    let config = root.join(config);
    let mut full = args.to_vec();
    full.extend_from_slice(&["--root", root.to_str().unwrap()]);
    full.extend_from_slice(&["--config", config.to_str().unwrap()]);
    let output = run(&full);
    assert_eq!(output.status.code(), Some(0), "{args:?}: {output:?}");
    stdout(&output)
}

fn check(config: &str) -> Value {
    serde_json::from_str(&output(config, &["playwright", "check", "--json"])).unwrap()
}

fn plan(config: &str) -> Value {
    let args = ["tests", "plan", "playwright", "--format", "json"];
    let change = ["--changed-file", "app/cart/page.tsx"];
    serde_json::from_str(&output(config, &[args.as_slice(), &change].concat())).unwrap()
}

#[test]
fn unread_settings_stay_quiet_when_no_match_is_lost() {
    // The spec opens another site and finds its selector by the default attribute.
    let report = check(".no-mistakes.yml");
    assert_eq!(report["summary"]["coveredRoutes"], 2, "{report}");
    assert_eq!(report["summary"]["coveredSelectors"], 1, "{report}");
    assert_eq!(report.get("browserSettingWarnings"), None, "{report}");
    assert_eq!(report.get("warnings"), None, "{report}");

    let plan = plan(".no-mistakes.yml");
    assert_eq!(plan["warnings"].as_array().unwrap().len(), 1, "{plan}");
    assert_eq!(plan["warnings"][0]["type"], "playwright-storage-state-unresolved");
}

#[test]
fn playwright_check_shows_lost_matches_and_exits_zero() {
    let report = check("lost.no-mistakes.yml");
    assert_eq!(
        report["browserSettingWarnings"],
        json!([LOST_BASE_URL, LOST_ATTRIBUTE]),
        "{report}"
    );
    // `warnings` stays for uncertain test selection, which exits 1.
    assert_eq!(report.get("warnings"), None, "{report}");

    let text = output("lost.no-mistakes.yml", &["playwright", "check"]);
    assert!(
        text.starts_with(&format!(
            "Warning: {LOST_BASE_URL}\nWarning: {LOST_ATTRIBUTE}\nRoutes: 2\n"
        )),
        "{text}"
    );
    assert!(text.ends_with("All routes and selectors covered.\n"));
}

#[test]
fn naming_the_attribute_in_the_config_ends_its_warning() {
    // `getByTestId("pay")` still matches nothing, because `pay` is a `data-testid`.
    let plan = plan("named-attribute.no-mistakes.yml");
    let warnings = plan["warnings"].as_array().unwrap();
    assert_eq!(warnings.len(), 1, "{plan}");
    assert_eq!(warnings[0]["message"], plan_message(LOST_BASE_URL, 6), "{plan}");
}

#[test]
fn a_strict_plan_shows_lost_matches_and_succeeds() {
    let plan = plan("lost.no-mistakes.yml");
    let warning = |line: u32, message: &str| {
        json!({
            "type": "playwright-browser-setting-unreadable",
            "message": plan_message(message, line),
            "file": "playwright.lost.config.ts",
            "line": line,
        })
    };
    assert_eq!(
        plan["warnings"],
        json!([warning(6, LOST_BASE_URL), warning(7, LOST_ATTRIBUTE)]),
        "{plan}"
    );
    assert_eq!(plan["fallback_triggered"], false, "{plan}");
    let text = output("lost.no-mistakes.yml", &["impacted-checks", "app/cart/page.tsx", "--format", "human"]);
    for warning in plan["warnings"].as_array().unwrap() {
        let line = &warning["line"];
        let message = warning["message"].as_str().unwrap();
        assert!(text.contains(&format!("warning: playwright.lost.config.ts:{line}: {message}")), "{text}");
    }
}
