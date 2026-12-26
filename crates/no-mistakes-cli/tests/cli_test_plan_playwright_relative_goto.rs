// no-mistakes-disable-file test-correspondence: CLI subprocess test exercises the compiled no-mistakes binary
use crate::common::{fixture, run, stdout};
use serde_json::Value;

fn report(args: &[&str]) -> Value {
    report_for("playwright-relative-goto", args)
}

fn report_for(case: &str, args: &[&str]) -> Value {
    let root = fixture(case);
    let mut full = args.to_vec();
    full.extend_from_slice(&["--root", root.to_str().unwrap()]);
    let output = run(&full);
    assert_eq!(output.status.code(), Some(0), "{args:?}: {output:?}");
    serde_json::from_str(&stdout(&output)).unwrap()
}

#[test]
fn relative_goto_preserves_the_base_directory_and_same_origin_absolute_paths() {
    let coverage = report(&["playwright", "check", "--json"]);
    assert_eq!(coverage["summary"]["uncoveredRoutes"], 0, "{coverage}");
    for (page, expected) in [
        (
            "app/photo/[id]/page.tsx",
            vec!["specs/absolute.spec.ts", "specs/relative.spec.ts"],
        ),
        ("app/cart/page.tsx", vec!["specs/relative.spec.ts"]),
        ("app/42/page.tsx", vec!["specs/root.spec.ts"]),
        ("app/manual/guide/page.tsx", vec!["specs/root.spec.ts"]),
        (
            "app/photo/tools/page.tsx",
            vec![
                "specs/alias-control.spec.ts",
                "specs/assign-label.spec.ts",
                "specs/clean-extend.spec.ts",
                "specs/computed-clean.spec.ts",
                "specs/derived-locale.spec.ts",
                "specs/fixture-native.spec.ts",
                "specs/fixture-neighbors.spec.ts",
                "specs/foreign-clean.spec.ts",
                "specs/independent-page.spec.ts",
                "specs/namespace-native.spec.ts",
                "specs/native-active.spec.ts",
                "specs/steps.spec.ts",
                "specs/suites.spec.ts",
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
        let plan = report(&[
            "tests",
            "plan",
            "playwright",
            "--changed-file",
            page,
            "--format",
            "json",
        ]);
        let mut actual: Vec<_> = plan["selected_tests"]
            .as_array()
            .unwrap()
            .iter()
            .map(|test| test["test_file"].as_str().unwrap())
            .collect();
        actual.sort_unstable();
        assert_eq!(actual, expected, "{plan}");
        assert_eq!(plan["fallback_triggered"], false);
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
            "specs/fixture-write.spec.ts",
            "specs/assign-page.spec.ts",
            "specs/alias-target.spec.ts",
            "specs/derived-use.spec.ts",
            "specs/foreign-use.spec.ts",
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
        assert_eq!(plan["warnings"], serde_json::json!([]), "{case}: {plan}");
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
    assert_eq!(plan["warnings"], serde_json::json!([]), "{plan}");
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

#[test]
fn ambiguous_guide_visits_warn_without_proving_an_edge() {
    let args = [
        "tests",
        "plan",
        "playwright",
        "--changed-file",
        "app/guide/page.tsx",
        "--format",
        "json",
    ];
    for case in [
        "orchard-known",
        "orchard-other",
        "orchard-compress",
        "orchard-member",
        "orchard-member-clean",
        "orchard-arm-clean",
        "orchard-require-clean",
        "orchard-outer-clean",
        "orchard-patch-clean",
        "orchard-patch-top-clean",
        "orchard-replace-clean",
        "orchard-scope-sibling",
        "orchard-scope-other",
        "orchard-scope-map-clean",
        "orchard-shared-clean",
        "orchard-namespace-clean",
        "orchard-member-sibling",
        "orchard-member-dynamic-clean",
        "orchard-reflect-clean",
        "orchard-branch-plain",
        "orchard-named",
        "orchard-named-function",
        "orchard-named-plain",
        "orchard-sibling",
        "orchard-arrow",
        "orchard-local-return",
        "orchard-unrelated",
        "orchard-plain",
        "orchard-untouched",
        "orchard-independent",
        "orchard-function",
        "orchard-wrapped-return",
    ] {
        let clean = report_for(case, &args);
        assert_eq!(
            clean["selected_tests"][0]["test_file"],
            "specs/pear.spec.ts"
        );
        assert_eq!(clean["warnings"], serde_json::json!([]));
    }
    for case in [
        "orchard-bare",
        "orchard-slash",
        "orchard-pattern",
        "orchard-written",
        "orchard-branches",
        "orchard-branch-arrow",
        "orchard-branch-declared",
        "orchard-branch-cycle",
        "orchard-choice",
        "orchard-mutated",
        "orchard-assigned",
        "orchard-renamed",
        "orchard-combined",
        "orchard-common",
        "orchard-fallback",
        "orchard-member-env",
        "orchard-arm",
        "orchard-require",
        "orchard-require-member",
        "orchard-require-arm",
        "orchard-require-lazy",
        "orchard-outer",
        "orchard-outer-alias",
        "orchard-patch",
        "orchard-patch-top",
        "orchard-replace",
        "orchard-scope-write",
        "orchard-scope-assign",
        "orchard-scope-map",
        "orchard-shared",
        "orchard-shared-export",
        "orchard-namespace",
        "orchard-namespace-arm",
        "orchard-member-dynamic",
        "orchard-member-write",
        "orchard-reflect",
        "orchard-descriptor",
        "orchard-named-write",
        "orchard-setting",
    ] {
        let plan = report_for(case, &args);
        assert_eq!(
            plan["selected_tests"],
            serde_json::json!([]),
            "{case}: {plan}"
        );
        let output = run(&[
            "playwright",
            "check",
            "--json",
            "--root",
            fixture(case).to_str().unwrap(),
        ]);
        assert_eq!(output.status.code(), Some(1));
        let coverage: Value = serde_json::from_str(&stdout(&output)).unwrap();
        assert_eq!(coverage["summary"]["coveredRoutes"], 0);
        let warning = &plan["warnings"][0];
        if case == "orchard-setting" {
            assert_eq!(warning["type"], "playwright-browser-setting-unreadable");
            assert_eq!(warning["file"], "playwright.config.ts");
            assert_eq!(coverage["browserSettingWarnings"][0], warning["message"]);
        } else {
            assert_eq!(
                warning["type"], "playwright-navigation-unresolved",
                "{case}: {plan}"
            );
            assert_eq!(warning["file"], "specs/pear.spec.ts");
            if !matches!(case, "orchard-bare" | "orchard-slash") {
                assert_eq!(
                    coverage["routes"][0]["possibleTests"],
                    serde_json::json!(["specs/pear.spec.ts"])
                );
            } else {
                assert!(coverage.get("warnings").is_none(), "{coverage}");
            }
        }
    }
}
