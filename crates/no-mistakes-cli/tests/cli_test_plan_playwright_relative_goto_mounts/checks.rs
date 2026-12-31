// no-mistakes-disable-file test-correspondence: child include slice of the parent CLI subprocess test
#[test]
fn escaping_to_the_origin_root_cannot_prove_coverage_under_an_unknown_mount() {
    let case = "playwright-escaped-root";
    let root = fixture(case);
    let checked = run(&[
        "playwright",
        "check",
        "--json",
        "--root",
        root.to_str().unwrap(),
    ]);
    assert_eq!(checked.status.code(), Some(1));
    let coverage: Value = serde_json::from_str(&stdout(&checked)).unwrap();
    assert_eq!(coverage["routes"][0]["covered"], false, "{coverage}");
    assert_eq!(
        coverage["routes"][0]["possibleTests"],
        serde_json::json!(["specs/visit.spec.ts"])
    );
    let plan = report_for(
        case,
        &[
            "tests",
            "plan",
            "playwright",
            "--changed-file",
            "app/page.tsx",
            "--json",
        ],
    );
    assert_eq!(plan["fallback_triggered"], false, "{plan}");
    assert!(
        plan["selected_tests"].as_array().unwrap().is_empty(),
        "{plan}"
    );
    let warnings = navigation_warnings(&plan);
    assert_eq!(warnings.len(), 1, "{plan}");
    assert_eq!(warnings[0]["type"], "playwright-navigation-unresolved");
    assert_eq!(warnings[0]["file"], "specs/visit.spec.ts");
}

#[test]
fn opaque_suite_reports_uncertainty_without_losing_the_visit() {
    let root = fixture("playwright-opaque-suite");
    let output = run(&[
        "playwright",
        "check",
        "--root",
        root.to_str().unwrap(),
        "--json",
    ]);
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    let coverage: Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert_eq!(coverage["summary"]["coveredRoutes"], 1, "{coverage}");
    for spec in ["specs/tools.spec.ts", "specs/suite-helper.spec.ts"] {
        assert!(
            coverage["warnings"]
                .as_array()
                .unwrap()
                .iter()
                .any(|warning| {
                    warning.to_string().contains(spec) && warning.to_string().contains("suite.use")
                }),
            "{coverage}"
        );
    }
    let plan = report_for(
        "playwright-opaque-suite",
        &[
            "tests",
            "plan",
            "playwright",
            "--changed-file",
            "app/photo/tools/page.tsx",
            "--format",
            "json",
        ],
    );
    for (spec, line) in [
        ("specs/tools.spec.ts", 5),
        ("specs/suite-helper.spec.ts", 7),
    ] {
        assert!(
            plan["selected_tests"]
                .as_array()
                .unwrap()
                .iter()
                .any(|entry| entry["test_file"] == spec),
            "{plan}"
        );
        assert!(
            navigation_warnings(&plan)
                .iter()
                .any(|w| w["file"] == spec && w["line"] == line),
            "{plan}"
        );
    }
}

#[test]
fn imported_factories_keep_middleware_separate_from_suite_options() {
    let case = "playwright-factory-suite";
    let report = super::report_status(case, &["playwright", "check", "--json"], 1);
    assert_eq!(
        report["routes"][0]["testsDetail"],
        serde_json::json!([
            {"file": "specs/createMiddleware.spec.ts", "name": "tools"},
            {"file": "specs/custom.spec.ts", "name": "tools"},
            {"file": "specs/options.spec.ts", "name": "ordinary", "describePath": ["locale"]}
        ]),
        "{report}"
    );
    let warnings = report["warnings"].as_array().unwrap();
    assert_eq!(warnings.len(), 3);
    let uses = ["suite", "custom", "returned"];
    for (warning, name) in warnings.iter().zip(uses) {
        assert!(warning.as_str().unwrap().contains(&format!("{name}.use")));
    }
    assert_eq!(
        report["routes"][0]["possibleTests"],
        serde_json::json!([
            "specs/anonymous.spec.ts",
            "specs/arrow.spec.ts",
            "specs/createCartTest.spec.ts",
            "specs/default.spec.ts",
            "specs/held.spec.ts",
            "specs/nested.spec.ts"
        ])
    );
    let page = "app/photo/tools/page.tsx";
    let related = report_for(case, &["playwright", "related", page, "--json"]);
    assert_eq!(related["tests"].as_array().unwrap().len(), 9, "{related}");
    let changed = "--changed-file";
    let args = ["tests", "plan", "playwright", changed, page, "--json"];
    let plan = report_for(case, &args);
    assert_eq!(plan["fallback_triggered"], false);
    let tests = plan["selected_tests"].as_array().unwrap();
    let selected: Vec<_> = tests.iter().map(|test| &test["test_file"]).collect();
    assert_eq!(selected.len(), 10);
    assert!(related["tests"]
        .as_array()
        .unwrap()
        .iter()
        .all(|spec| selected.contains(&spec)));
}
