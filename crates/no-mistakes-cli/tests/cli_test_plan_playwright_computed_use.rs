// no-mistakes-disable-file test-correspondence: CLI subprocess test exercises the compiled no-mistakes binary
use super::{fixture, navigation_warnings, report_for, run, stdout, Value};

#[test]
fn computed_suite_options_resolve_routes_without_narrowing_plans() {
    let case = "playwright-computed-use";
    let root = fixture(case);
    let output = run(&[
        "playwright",
        "check",
        "--root",
        root.to_str().unwrap(),
        "--json",
    ]);
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    let coverage: Value = serde_json::from_str(&stdout(&output)).unwrap();
    let routes = coverage["routes"].as_array().unwrap();
    let tests = |file: &str| &routes.iter().find(|r| r["file"] == file).unwrap()["tests"];
    let cart = "app/cart/tools/page.tsx";
    let photo = "app/photo/tools/page.tsx";
    assert_eq!(
        tests(cart),
        &serde_json::json!([
            "specs/constant.spec.ts",
            "specs/control.spec.ts",
            "specs/direct.spec.ts",
            "specs/inside.spec.ts",
            "specs/sibling.spec.ts"
        ])
    );
    assert_eq!(
        tests(photo),
        &serde_json::json!([
            "specs/ordinary.spec.ts",
            "specs/same.spec.ts",
            "specs/sibling.spec.ts"
        ])
    );
    let warnings = coverage["warnings"].as_array().unwrap();
    assert_eq!(warnings.len(), 2, "{coverage}");
    assert!(warnings[0]
        .as_str()
        .unwrap()
        .contains("environment.spec.ts:6: cannot determine whether cartTest.use"));
    assert!(warnings[1]
        .as_str()
        .unwrap()
        .contains("opaque.spec.ts:9: cannot determine whether cartTest.use"));
    for route in [photo, cart] {
        let plan = report_for(
            case,
            &[
                "tests",
                "plan", "playwright",
                "--full-suite-threshold=off",
                "--changed-file",
                route,
                "--json",
            ],
        );
        assert_eq!(plan["fallback_triggered"], false);
        let mut selected: Vec<_> = plan["selected_tests"]
            .as_array()
            .unwrap()
            .iter()
            .map(|entry| entry["test_file"].as_str().unwrap())
            .collect();
        selected.sort_unstable();
        let expected = if route == cart {
            vec![
                "specs/constant.spec.ts",
                "specs/control.spec.ts",
                "specs/direct.spec.ts",
                "specs/inside.spec.ts",
                "specs/sibling.spec.ts",
            ]
        } else {
            vec![
                "specs/constant.spec.ts",
                "specs/direct.spec.ts",
                "specs/environment.spec.ts",
                "specs/inside.spec.ts",
                "specs/opaque.spec.ts",
                "specs/ordinary.spec.ts",
                "specs/same.spec.ts",
                "specs/sibling.spec.ts",
            ]
        };
        assert_eq!(selected, expected, "{plan}");
        let warnings: Vec<_> = navigation_warnings(&plan)
            .into_iter()
            .map(|w| (w["file"].as_str().unwrap(), w["line"].as_u64().unwrap()))
            .collect();
        let mut expected = vec![
            ("specs/environment.spec.ts", 6),
            ("specs/opaque.spec.ts", 9),
        ];
        if route == photo {
            expected.push(("specs/control.spec.ts", 5));
        }
        if route == cart {
            expected.extend([
                ("specs/environment.spec.ts", 7),
                ("specs/opaque.spec.ts", 10),
                ("specs/same.spec.ts", 6),
            ]);
        }
        expected.sort_unstable();
        assert_eq!(warnings, expected);
    }
}

#[test]
fn readable_overrides_win_and_opaque_calls_require_a_test_receiver() {
    let root = fixture("playwright-use-guards");
    let output = run(&[
        "playwright",
        "check",
        "--root",
        root.to_str().unwrap(),
        "--json",
    ]);
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    let coverage: Value = serde_json::from_str(&stdout(&output)).unwrap();
    let routes = coverage["routes"].as_array().unwrap();
    let warnings = coverage["warnings"].as_array().unwrap();
    insta::assert_snapshot!(
        "suite_option_warnings",
        serde_json::to_string_pretty(warnings).unwrap()
    );
    // Check each spec independently so an extra warning cannot mask a missing one.
    for (name, route, warning_line) in [
        ("merged", None, Some(5)),
        // The star export proves cartTest is a test, but the options are opaque.
        ("barrel", None, Some(5)),
        ("opaque-forms", None, Some(6)),
        ("harmless", Some("photo"), None),
        ("page-first", None, None),
        ("base-first", None, None),
        ("nested-page", None, None),
        ("or-base", Some("cart"), None),
        ("spread-base", Some("cart"), None),
        ("spread-page", None, None),
        ("branch", None, Some(5)),
        ("constant", Some("cart"), None),
        ("computed-key", Some("photo"), None),
        ("computed-key-held", Some("photo"), None),
        ("computed-key-factory", Some("photo"), None),
        ("computed-key-import-factory", Some("photo"), None),
        ("computed-key-base", None, Some(5)),
        ("computed-key-unreadable", None, Some(4)),
        ("device-factory", Some("cart"), None),
        ("devices", Some("photo"), None),
        ("held-branch", None, Some(6)),
        ("held-constant", Some("cart"), None),
        ("held-spread", Some("cart"), None),
        ("import-spread", None, Some(5)),
        ("known", Some("cart"), None),
        ("let", None, Some(6)),
        ("literal", Some("cart"), None),
        ("logical", None, Some(5)),
        ("mixed-baseURL", Some("cart"), None),
        ("mixed-browser", None, None),
        ("mixed-context", None, None),
        ("mixed-contextOptions", None, None),
        ("mixed-page", None, None),
        ("mock-known", Some("photo"), Some(4)),
        ("plain-branch", Some("photo"), None),
        ("plain-spread", Some("photo"), None),
        ("property", None, Some(6)),
        ("reassigned", None, Some(7)),
        ("test-conditional", None, Some(5)),
        ("test-held", None, Some(7)),
        ("test-imported", None, Some(5)),
        ("test-local", None, Some(6)),
        ("test-member", None, Some(5)),
        ("test-spread", None, Some(5)),
        ("undefined-branch", Some("photo"), None),
        ("empty-branches", Some("photo"), None),
        ("written-held", None, Some(7)),
    ] {
        let spec = format!("specs/{name}.spec.ts");
        let covered: Vec<_> = routes
            .iter()
            .filter(|r| {
                r["tests"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|test| test == &spec)
            })
            .map(|r| r["file"].as_str().unwrap())
            .collect();
        assert_eq!(
            covered,
            route
                .map(|dir| format!("app/{dir}/tools/page.tsx"))
                .into_iter()
                .collect::<Vec<_>>(),
            "{spec}"
        );
        let messages: Vec<_> = warnings
            .iter()
            .map(|w| w.as_str().unwrap())
            .filter(|message| message.contains(&format!("{spec}:")))
            .collect();
        assert_eq!(
            messages.len(),
            if name == "opaque-forms" {
                8
            } else {
                usize::from(warning_line.is_some())
            },
            "{spec}: {messages:?}"
        );
        if let Some(line) = warning_line {
            let receiver = if name == "mock-known" {
                "mockApi"
            } else {
                "cartTest"
            };
            assert!(
                messages[0].contains(&format!(
                    "{spec}:{line}: cannot determine whether {receiver}.use"
                )),
                "{messages:?}"
            );
        }
    }
}

#[test]
fn suite_option_matrix_records_readable_cases_and_uncertain_controls() {
    let root = fixture("playwright-use-matrix");
    let output = run(&[
        "playwright",
        "check",
        "--root",
        root.to_str().unwrap(),
        "--json",
    ]);
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    let coverage: Value = serde_json::from_str(&stdout(&output)).unwrap();
    let routes = coverage["routes"].as_array().unwrap();
    let warnings = coverage["warnings"].as_array().unwrap();
    let mut specs: Vec<_> = std::fs::read_dir(root.join("specs"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|name| name.ends_with(".spec.ts"))
        .collect();
    specs.sort_unstable();
    let rows: Vec<_> = specs
        .into_iter()
        .map(|file| {
            let spec = format!("specs/{file}");
            let covered: Vec<_> = routes
                .iter()
                .filter(|route| {
                    route["tests"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .any(|test| test == &spec)
                })
                .map(|route| route["route"].as_str().unwrap())
                .collect();
            let messages: Vec<_> = warnings
                .iter()
                .map(|warning| warning.as_str().unwrap())
                .filter(|warning| warning.contains(&format!("{spec}:")))
                .collect();
            serde_json::json!({
                "spec": file,
                "routes": covered,
                "warnings": messages,
            })
        })
        .collect();
    insta::assert_snapshot!(
        "suite_option_matrix",
        serde_json::to_string_pretty(&rows).unwrap()
    );
}

#[test]
fn opaque_middleware_calls_leave_a_passing_project_quiet() {
    let coverage = report_for("playwright-mock-use", &["playwright", "check", "--json"]);
    assert!(coverage["warnings"].is_null(), "{coverage}");
    assert_eq!(coverage["routes"][0]["route"], "/photo/tools");
    assert_eq!(
        coverage["routes"][0]["tests"],
        serde_json::json!([
            "specs/mock-conditional.spec.ts",
            "specs/mock-held.spec.ts",
            "specs/mock-imported.spec.ts",
            "specs/mock-local.spec.ts",
            "specs/mock-locale.spec.ts",
            "specs/mock-member.spec.ts",
            "specs/mock-spread.spec.ts",
            "specs/package.spec.ts",
        ])
    );
}

#[test]
fn suite_options_follow_factory_results_and_warn_on_unresolved_arguments() {
    let report = super::report_status(
        "playwright-use-options",
        &["playwright", "check", "--json"],
        1,
    );
    let routes = report["routes"].as_array().unwrap();
    let specs = |route: &str| &routes.iter().find(|r| r["route"] == route).unwrap()["tests"];
    assert_eq!(
        specs("/cart/tools"),
        &serde_json::json!([
            "specs/awaited.spec.ts",
            "specs/extended.spec.ts",
            "specs/namespace.spec.ts",
            "specs/native-await.spec.ts",
            "specs/native.spec.ts",
            "specs/scoped.spec.ts",
            "specs/spread-control.spec.ts",
            "specs/written.spec.ts"
        ])
    );
    assert_eq!(
        specs("/photo/tools"),
        &serde_json::json!([
            "specs/imported-helper-control.spec.ts",
            "specs/locale.spec.ts",
            "specs/native-locale.spec.ts",
            "specs/quiet.spec.ts"
        ])
    );
    let warnings = report["warnings"].as_array().unwrap();
    assert_eq!(warnings.len(), 8, "{report}");
    for prefix in [
        "specs/destructure.spec.ts:5: cannot determine whether namedTest.use",
        "specs/dynamic.spec.ts:4: cannot determine whether namedTest.use",
        "specs/imported-helper.spec.ts:3: cannot determine whether test.use",
        "specs/namespace-opaque.spec.ts:2: cannot determine whether pw.test.use",
        "specs/native-opaque.spec.ts:2: cannot determine whether test.use",
        "specs/parameter.spec.ts:4: cannot determine whether namedTest.use",
        "specs/spread-first.spec.ts:3: cannot determine whether test.use",
        "specs/spread-last.spec.ts:3: cannot determine whether test.use",
    ] {
        assert!(
            warnings
                .iter()
                .any(|w| w.as_str().unwrap().starts_with(prefix)),
            "{warnings:?}"
        );
    }

    let plan = super::report_for(
        "playwright-use-options",
        &[
            "tests",
            "plan",
            "playwright",
            "--changed-file",
            "app/cart/tools/page.tsx",
            "--json",
        ],
    );
    assert_eq!(plan["fallback_triggered"], false);
    for file in [
        "specs/spread-control.spec.ts",
        "specs/spread-first.spec.ts",
        "specs/spread-last.spec.ts",
    ] {
        assert!(
            plan["selected_tests"]
                .as_array()
                .unwrap()
                .iter()
                .any(|test| test["test_file"] == file),
            "{file} in {plan}"
        );
    }
    assert!(
        !warnings
            .iter()
            .any(|warning| warning.as_str().unwrap().contains("skipped-opaque.spec.ts")),
        "{warnings:?}"
    );

    let skipped = super::report_status(
        "playwright-use-options",
        &["playwright", "check", "--allow-skipped-tests", "--json"],
        1,
    );
    let warnings = skipped["warnings"].as_array().unwrap();
    assert!(
        warnings.iter().any(|warning| warning
            .as_str()
            .unwrap()
            .starts_with("specs/skipped-opaque.spec.ts:2: cannot determine whether test.use")),
        "{warnings:?}"
    );
}

#[path = "cli_test_plan_playwright_option_writes.rs"]
mod option_writes;

#[test]
fn factory_page_replacement_keeps_route_dependent_text_links_possible() {
    let case = "playwright-factory-locator";
    let component = "app/photo/tools/ToolPanel.tsx";
    let spec = "specs/tools.spec.ts";
    let related = report_for(case, &["playwright", "related", component, "--json"]);
    assert_eq!(related["tests"], serde_json::json!([spec]));

    let edges = report_for(case, &["playwright", "edges", "--json"]);
    assert_eq!(edges["edges"], serde_json::json!([]));
    let possible = edges["possibleEdges"].as_array().unwrap();
    assert!(possible.iter().any(|edge| edge["kind"] == "route"));
    assert!(
        possible.iter().any(|edge| {
            edge["kind"] == "locatorText"
                && edge["appFile"] == component
                && edge["testFile"] == spec
                && edge["reasons"] == serde_json::json!(["route-signal"])
        }),
        "{edges}"
    );

    // The page import also selects this spec, but only the text locator
    // gives the graph a direct link from the component to the spec.
    let plan = report_for(
        case,
        &[
            "tests",
            "plan", "playwright",
            "--full-suite-threshold=off",
            "--changed-file",
            component,
            "--json",
        ],
    );
    let selected = &plan["selected_tests"][0];
    assert_eq!(selected["test_file"], spec);
    assert_eq!(
        selected["reasons"][0]["via"],
        serde_json::json!(["selector"])
    );

    let graph = report_for(case, &["dependents", component, "--format", "json"]);
    assert!(
        graph["files"].as_array().unwrap().iter().any(|file| {
            file["path"] == spec
                && file["via"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|kind| kind == "selector")
        }),
        "{graph}"
    );
}

#[path = "cli_test_plan_playwright_extended.rs"]
mod extended;

pub(super) fn check_relative_warnings(coverage: &Value) {
    assert_eq!(coverage["warnings"],serde_json::json!([
    "specs/apricot.spec.ts:3: cannot determine whether orchard.use changes the project page. Use a statically bound test and literal options.",
    "specs/custom-browser.spec.ts:12: cannot determine whether the fixture chain for test changes the project page. Use a statically bound test and literal options.",
    "specs/custom-context.spec.ts:8: cannot determine whether the fixture chain for test changes the project page. Use a statically bound test and literal options.",
    "specs/custom-page.spec.ts:8: cannot determine whether the fixture chain for test changes the project page. Use a statically bound test and literal options.",
    "specs/default-extend.spec.ts:5: cannot determine whether the fixture chain for test changes the project page. Use a statically bound test and literal options.",
    "specs/default.spec.ts:3: cannot determine whether the fixture chain for test changes the project page. Use a statically bound test and literal options.",
    "specs/external-only.spec.ts:3: cannot determine whether the fixture chain for test changes the project page. Use a statically bound test and literal options.",
    "specs/fixture-neighbors.spec.ts:15: cannot determine whether the fixture chain for opaque changes the project page. Use a statically bound test and literal options.",
    "specs/linden-key.spec.ts:4: cannot determine whether cartTest.use changes the project page. Use a statically bound test and literal options.",
    "specs/merged.spec.ts:6: cannot determine whether the fixture chain for test changes the project page. Use a statically bound test and literal options.",
    "specs/package-extend.spec.ts:5: cannot determine whether the fixture chain for test changes the project page. Use a statically bound test and literal options.",
    "specs/package.spec.ts:3: cannot determine whether test.use changes the project page. Use a statically bound test and literal options.",
    "specs/package.spec.ts:5: cannot determine whether the fixture chain for test changes the project page. Use a statically bound test and literal options.",
    "specs/spread.spec.ts:5: cannot determine whether the fixture chain for test changes the project page. Use a statically bound test and literal options.",
    "specs/sprig-spread.spec.ts:5: cannot determine whether alias.use changes the project page. Use a statically bound test and literal options.",
    "specs/sprig.spec.ts:4: cannot determine whether orchard.use changes the project page. Use a statically bound test and literal options.",
    "specs/unknown.spec.ts:3: cannot determine whether test.use changes the project page. Use a statically bound test and literal options."
]));
}
