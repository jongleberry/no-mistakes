// no-mistakes-disable-file test-correspondence: CLI subprocess test exercises the compiled no-mistakes binary
use crate::common::{fixture, run, stdout};
use serde_json::Value;

fn report(args: &[&str]) -> Value {
    report_for("playwright-relative-goto", args)
}

fn report_for(case: &str, args: &[&str]) -> Value {
    report_status(case, args, 0)
}

fn report_status(case: &str, args: &[&str], status: i32) -> Value {
    let root = fixture(case);
    let mut full = args.to_vec();
    // Option-write regressions inspect individual readers even on wide routes.
    if case == "playwright-option-writes" && args.starts_with(&["tests", "plan"]) {
        full.extend(["--full-suite-threshold", "off"]);
    }
    full.extend_from_slice(&["--root", root.to_str().unwrap()]);
    let output = run(&full);
    assert_eq!(output.status.code(), Some(status), "{args:?}: {output:?}");
    serde_json::from_str(&stdout(&output)).unwrap()
}

#[test]
fn relative_goto_preserves_the_base_directory_and_same_origin_absolute_paths() {
    let args = ["playwright", "check", "--json"];
    let coverage = report_status("playwright-relative-goto", &args, 1);
    assert_eq!(coverage["summary"]["uncoveredRoutes"], 0, "{coverage}");
    assert_eq!(
        coverage["warnings"],
        serde_json::json!([
            "specs/linden-key.spec.ts:4: cannot determine whether cartTest.use changes the project page. Use a statically bound test and literal options.",
            "specs/unknown.spec.ts:3: cannot determine whether test.use changes the project page. Use a statically bound test and literal options."
        ]),
        "{coverage}"
    );
    for (page, expected) in [
        (
            "app/photo/[id]/page.tsx",
            vec![
                "specs/absolute.spec.ts",
                "specs/linden-key.spec.ts",
                "specs/relative.spec.ts",
                "specs/template.spec.ts",
            ],
        ),
        ("app/cart/page.tsx", vec!["specs/relative.spec.ts"]),
        ("app/42/page.tsx", vec!["specs/root.spec.ts"]),
        ("app/manual/guide/page.tsx", vec!["specs/root.spec.ts"]),
        (
            "app/photo/tools/page.tsx",
            vec![
                "specs/alias-control.spec.ts",
                "specs/apricot-clean.spec.ts",
                "specs/assign-label.spec.ts",
                "specs/batch-clean.spec.ts",
                "specs/birch-alias-clean.spec.ts",
                "specs/birch-clean.spec.ts",
                "specs/clean-extend.spec.ts",
                "specs/computed-clean.spec.ts",
                "specs/derived-locale.spec.ts",
                "specs/fixture-native.spec.ts",
                "specs/fixture-neighbors.spec.ts",
                "specs/foreign-clean.spec.ts",
                "specs/hazel-clean.spec.ts",
                "specs/hazel-tuple-clean.spec.ts",
                "specs/independent-page.spec.ts",
                "specs/juniper-clean.spec.ts",
                "specs/juniper-offset-clean.spec.ts",
                "specs/kestrel-clean.spec.ts",
                "specs/kestrel-list-clean.spec.ts",
                "specs/kestrel-nested-clean.spec.ts",
                "specs/kite-alias-clean.spec.ts",
                "specs/kite-clean.spec.ts",
                "specs/leveret-clean.spec.ts",
                "specs/leveret-list-clean.spec.ts",
                "specs/leveret-nested-clean.spec.ts",
                "specs/linden-clean.spec.ts",
                "specs/linden-key-clean.spec.ts",
                "specs/linden-object-clean.spec.ts",
                "specs/linnet-alias-clean.spec.ts",
                "specs/linnet-clean.spec.ts",
                "specs/mock-server.spec.ts",
                "specs/namespace-native.spec.ts",
                "specs/native-active.spec.ts",
                "specs/oriole-alias-clean.spec.ts",
                "specs/oriole-clean.spec.ts",
                "specs/piper-clean.spec.ts",
                "specs/piper-space-clean.spec.ts",
                "specs/quill-clean.spec.ts",
                "specs/quill-rest-clean.spec.ts",
                "specs/scope-extended.spec.ts",
                "specs/scope-helper.spec.ts",
                "specs/scope-named.spec.ts",
                "specs/scope-only.spec.ts",
                "specs/scope-opaque.spec.ts",
                "specs/scope-renamed.spec.ts",
                "specs/scope-siblings.spec.ts",
                "specs/scope-untitled.spec.ts",
                "specs/sprig-clean.spec.ts",
                "specs/steps.spec.ts",
                "specs/suites.spec.ts",
                "specs/tree.spec.ts",
                "specs/unrelated.spec.ts",
            ],
        ),
        ("app/café/page.tsx", vec!["specs/unicode.spec.ts"]),
    ] {
        let covered = coverage["routes"]
            .as_array()
            .unwrap()
            .iter()
            .find(|entry| entry["file"] == page)
            .unwrap();
        assert_eq!(covered["tests"], serde_json::json!(expected), "{coverage}");
        let args = ["tests", "plan", "playwright", "--changed-file", page];
        let plan = report(&[&args[..], &["--format", "json"]].concat());
        let mut actual: Vec<_> = plan["selected_tests"]
            .as_array()
            .unwrap()
            .iter()
            .map(|test| test["test_file"].as_str().unwrap())
            .collect();
        actual.sort_unstable();
        assert_eq!(actual, expected, "{plan}");
        assert_eq!(plan["fallback_triggered"], false);
        assert!(
            !navigation_warnings(&plan).iter().any(|warning| {
                (warning["file"] == "specs/scope-opaque.spec.ts" && warning["line"] == 6)
                    || (warning["file"] == "specs/suite-options.spec.ts" && warning["line"] == 4)
            }),
            "{plan}"
        );
        for spec in [
            "specs/override.spec.ts",
            "specs/computed-use.spec.ts",
            "specs/extended.spec.ts",
            "specs/unknown.spec.ts",
            "specs/spread.spec.ts",
            "specs/context.spec.ts",
            "specs/browser.spec.ts",
            "specs/imported.spec.ts",
            "specs/package.spec.ts",
            "specs/default.spec.ts",
            "specs/default-extend.spec.ts",
            "specs/aliased.spec.ts",
            "specs/local-use.spec.ts",
            "specs/external-only.spec.ts",
            "specs/required.spec.ts",
            "specs/dual.spec.ts",
            "specs/imported-page.spec.ts",
            "specs/shadowed-page.spec.ts",
            "specs/shadowed-test.spec.ts",
            "specs/written-page.spec.ts",
            "specs/hazel.spec.ts",
            "specs/hazel-tuple.spec.ts",
            "specs/linden.spec.ts",
            "specs/linden-key.spec.ts",
            "specs/linden-object.spec.ts",
            "specs/juniper.spec.ts",
            "specs/juniper-offset.spec.ts",
            "specs/kestrel.spec.ts",
            "specs/kestrel-list.spec.ts",
            "specs/kestrel-nested.spec.ts",
            "specs/kite.spec.ts",
            "specs/kite-alias.spec.ts",
            "specs/leveret.spec.ts",
            "specs/leveret-list.spec.ts",
            "specs/leveret-nested.spec.ts",
            "specs/linnet.spec.ts",
            "specs/linnet-alias.spec.ts",
            "specs/oriole.spec.ts",
            "specs/oriole-alias.spec.ts",
            "specs/piper.spec.ts",
            "specs/piper-space.spec.ts",
            "specs/quill.spec.ts",
            "specs/quill-rest.spec.ts",
            "specs/birch.spec.ts",
            "specs/birch-alias.spec.ts",
            "specs/fixture-write.spec.ts",
            "specs/assign-page.spec.ts",
            "specs/alias-target.spec.ts",
            "specs/derived-use.spec.ts",
            "specs/foreign-use.spec.ts",
            "specs/apricot.spec.ts",
            "specs/sprig.spec.ts",
            "specs/sprig-spread.spec.ts",
            "specs/foreign-space.spec.ts",
            "specs/mixed-page.spec.ts",
            "specs/custom-page.spec.ts",
            "specs/custom-context.spec.ts",
            "specs/custom-options.spec.ts",
            "specs/custom-browser.spec.ts",
            "specs/namespace.spec.ts",
            "specs/package-extend.spec.ts",
            "specs/merged.spec.ts",
        ]
        .into_iter()
        .chain(
            [
                "specs/fixture-neighbors.spec.ts",
                "specs/steps.spec.ts",
                "specs/suites.spec.ts",
            ]
            .into_iter()
            .filter(|spec| !actual.contains(spec)),
        ) {
            assert!(
                plan["warnings"].as_array().unwrap().iter().any(|warning| {
                    warning["type"] == "playwright-navigation-unresolved" && warning["file"] == spec
                }),
                "{plan}"
            );
        }
    }
}

// Planning reports unreadable redirects independently of mount resolution.
fn navigation_warnings(plan: &Value) -> Vec<&Value> {
    plan["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|warning| warning["type"] != "playwright-next-config-unreadable")
        .collect()
}

#[test]
fn wrapped_next_configs_and_pathless_bases_keep_route_credit() {
    for case in [
        "orchard-single",
        "orchard-nested",
        "orchard-local",
        "orchard-factory",
        "orchard-literal",
        "orchard-origin",
    ] {
        let checked = report_for(case, &["check", "--format", "json"]);
        for field in ["rules", "advisories", "warnings"] {
            assert_eq!(checked[field], serde_json::json!([]), "{case}: {checked}");
        }
        let coverage = report_for(case, &["playwright", "check", "--json"]);
        assert_eq!(
            coverage["summary"]["coveredRoutes"], 1,
            "{case}: {coverage}"
        );
        let plan = report_for(
            case,
            &[
                "tests",
                "plan",
                "playwright",
                "--changed-file",
                "app/fruit/page.tsx",
                "--format",
                "json",
            ],
        );
        assert_eq!(
            plan["selected_tests"][0]["test_file"], "specs/plum.spec.ts",
            "{case}: {plan}"
        );
        assert!(navigation_warnings(&plan).is_empty(), "{case}: {plan}");
    }
}

#[test]
fn unreadable_mount_keeps_a_catch_all_reached_by_both_paths() {
    let case = "orchard-invariant";
    let coverage = report_for(case, &["playwright", "check", "--json"]);
    assert_eq!(coverage["summary"]["coveredRoutes"], 1, "{coverage}");
    let checked = report_for(case, &["check", "--format", "json"]);
    assert_eq!(checked["rules"], serde_json::json!([]));
    let plan = report_for(
        case,
        &[
            "tests",
            "plan",
            "playwright",
            "--changed-file",
            "app/[...parts]/page.tsx",
            "--format",
            "json",
        ],
    );
    assert_eq!(
        plan["selected_tests"][0]["test_file"], "specs/plum.spec.ts",
        "{plan}"
    );
    assert!(navigation_warnings(&plan).is_empty(), "{plan}");
}

#[test]
fn unreadable_spread_reports_once_on_config_for_both_possible_pages() {
    let root = fixture("orchard-spread");
    let output = run(&[
        "check",
        "--format",
        "json",
        "--root",
        root.to_str().unwrap(),
    ]);
    assert_eq!(output.status.code(), Some(1));
    let result: Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert_eq!(result["rules"].as_array().unwrap().len(), 1, "{result}");
    assert_eq!(result["rules"][0]["file"], "next.config.ts");
    assert_eq!(result["rules"][0]["target"], "basePath");
}

#[test]
fn unreadable_next_mount_keeps_the_spec_in_the_planner_warning() {
    let report = |args: &[&str]| report_for("playwright-unknown-mount", args);
    let root = fixture("playwright-unknown-mount");
    let checked = run(&[
        "playwright",
        "check",
        "--json",
        "--root",
        root.to_str().unwrap(),
    ]);
    assert_eq!(checked.status.code(), Some(1));
    let coverage: Value = serde_json::from_str(&stdout(&checked)).unwrap();
    assert_eq!(
        coverage["warnings"].as_array().unwrap().len(),
        1,
        "{coverage}"
    );
    assert!(coverage["warnings"][0]
        .as_str()
        .unwrap()
        .contains("next.config.ts:3"));
    for route in coverage["routes"].as_array().unwrap() {
        if route["route"] == "/" {
            assert_eq!(route["covered"], true, "{coverage}");
            continue;
        }
        if route["route"] == "/outside" {
            assert!(route.get("possibleTests").is_none());
            continue;
        }
        assert_eq!(
            route["possibleTests"],
            serde_json::json!(["specs/escape.spec.ts", "specs/mount.spec.ts"]),
            "{route}"
        );
        assert_eq!(route["covered"], false);
    }
    let checked = run(&[
        "check",
        "--format",
        "json",
        "--root",
        root.to_str().unwrap(),
    ]);
    assert_eq!(checked.status.code(), Some(1), "{checked:?}");
    let result: Value = serde_json::from_str(&stdout(&checked)).unwrap();
    assert_eq!(result["rules"].as_array().unwrap().len(), 1, "{result}");
    assert_eq!(result["rules"][0]["target"], "/outside", "{result}");
    assert_eq!(
        result["advisories"].as_array().unwrap().len(),
        1,
        "{result}"
    );
    assert_eq!(result["advisories"][0]["file"], "next.config.ts");
    assert!(
        result["advisories"].to_string().contains("basePath"),
        "{result}"
    );
    let plan = report(&[
        "tests",
        "plan",
        "playwright",
        "--changed-file",
        "app/guide/page.tsx",
        "--format",
        "json",
    ]);
    assert!(
        plan["selected_tests"].as_array().unwrap().is_empty(),
        "{plan}"
    );
    let landing = report(&[
        "tests",
        "plan",
        "playwright",
        "--changed-file",
        "app/page.tsx",
        "--format",
        "json",
    ]);
    assert!(
        landing["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|warning| {
                warning["type"] == "playwright-navigation-unresolved"
                    && warning["file"] == "specs/landing.spec.ts"
            }),
        "{landing}"
    );
    for spec in ["specs/escape.spec.ts", "specs/mount.spec.ts"] {
        assert!(
            plan["warnings"].as_array().unwrap().iter().any(|warning| {
                warning["type"] == "playwright-navigation-unresolved" && warning["file"] == spec
            }),
            "{plan}"
        );
    }
}

#[test]
fn absolute_navigation_can_reach_a_page_under_a_next_mount() {
    let report = |args: &[&str]| report_for("playwright-app-mount", args);
    let coverage = report(&["playwright", "check", "--json"]);
    assert_eq!(coverage["summary"]["coveredRoutes"], 4, "{coverage}");
    for page in coverage["routes"].as_array().unwrap() {
        assert!(
            !page["tests"]
                .as_array()
                .unwrap()
                .iter()
                .any(|spec| spec == "specs/outside.spec.ts"),
            "{coverage}"
        );
    }
    assert_eq!(
        coverage["routes"]
            .as_array()
            .unwrap()
            .iter()
            .find(|row| row["route"] == "/photo/guide")
            .unwrap()["tests"],
        serde_json::json!(["specs/relative.spec.ts"]),
        "{coverage}"
    );
    let plan = report(&[
        "tests",
        "plan",
        "playwright",
        "--changed-file",
        "app/guide/page.tsx",
        "--format",
        "json",
    ]);
    assert_eq!(
        plan["selected_tests"].as_array().unwrap().len(),
        2,
        "{plan}"
    );
    assert_eq!(
        plan["selected_tests"][0]["test_file"], "specs/mount.spec.ts",
        "{plan}"
    );
    assert_eq!(
        plan["selected_tests"][1]["test_file"], "specs/relative.spec.ts",
        "{plan}"
    );
}

#[path = "cli_test_plan_playwright_relative_goto_mounts.rs"]
mod mounts;

#[test]
fn removed_page_hints_keep_the_project_directory() {
    let case = "playwright-removed-directory";
    for (diff, expected) in [
        ("photo.diff", vec!["specs/photo.spec.ts"]),
        ("42.diff", vec![]),
    ] {
        let path = fixture(case).join(diff);
        let plan = report_for(
            case,
            &[
                "tests",
                "plan",
                "playwright",
                "--diff",
                path.to_str().unwrap(),
                "--json",
            ],
        );
        assert_eq!(plan["fallback_triggered"], false, "{plan}");
        let selected: Vec<_> = plan["selected_tests"]
            .as_array()
            .unwrap()
            .iter()
            .map(|test| test["test_file"].as_str().unwrap())
            .collect();
        assert_eq!(selected, expected, "{plan}");
    }
}

#[path = "cli_test_plan_playwright_computed_use.rs"]
mod computed_use;
