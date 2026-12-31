// no-mistakes-disable-file test-correspondence: CLI subprocess test exercises the compiled no-mistakes binary
use super::{fixture, navigation_warnings, report_for, run, stdout, Value};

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
        "orchard-merlin",
        "orchard-merlin-clean",
        "orchard-finch-array",
        "orchard-finch-array-clean",
        "orchard-finch",
        "orchard-finch-spread",
        "orchard-finch-clean",
        "orchard-finch-conditional-clean",
        "orchard-plover-clean",
        "orchard-sumac-runtime-clean",
        "orchard-sumac-alias-clean",
        "orchard-sumac",
        "orchard-sumac-clean",
        "orchard-rosehip-offset-clean",
        "orchard-rosehip-clean",
        "orchard-cottonwood-choice-clean",
        "orchard-cottonwood-rest-clean",
        "orchard-cottonwood-clean",
        "orchard-hickory-alias-clean",
        "orchard-hickory-key-clean",
        "orchard-hickory-clean",
        "orchard-acorn-nested-clean",
        "orchard-acorn-clean",
        "orchard-pearwood-nested-clean",
        "orchard-pearwood-index-clean",
        "orchard-pearwood-clean",
        "orchard-loquat-forward-clean",
        "orchard-loquat-destructured-clean",
        "orchard-loquat-default-clean",
        "orchard-loquat-offset-clean",
        "orchard-loquat-clean",
        "orchard-ash-rest-clean",
        "orchard-ash-index-clean",
        "orchard-ash-clean",
        "orchard-elm-choice-clean",
        "orchard-elm-key-clean",
        "orchard-elm-clean",
        "orchard-maple-deep-clean",
        "orchard-maple-index-clean",
        "orchard-maple-clean",
        "orchard-willow-member-clean",
        "orchard-willow-alias-clean",
        "orchard-willow-clean",
        "orchard-alder-choice-clean",
        "orchard-alder-key-clean",
        "orchard-alder-clean",
        "orchard-damson-unknown-clean",
        "orchard-damson-alias-clean",
        "orchard-damson-clean",
        "orchard-pluot-key-clean",
        "orchard-pluot-dynamic-clean",
        "orchard-pluot-clean",
        "orchard-citrus-default-clean",
        "orchard-citrus-tail-clean",
        "orchard-citrus-key-clean",
        "orchard-citrus-clean",
        "orchard-rowan-dynamic-clean",
        "orchard-rowan-clean",
        "orchard-mulberry-map-clean",
        "orchard-mulberry-rest-clean",
        "orchard-mulberry-unknown-clean",
        "orchard-mulberry-clean",
        "orchard-vine-key-clean",
        "orchard-vine-array-clean",
        "orchard-vine-clean",
        "orchard-quince-branch-clean",
        "orchard-quince-clean",
        "orchard-fern-clean",
        "orchard-fig-default-clean",
        "orchard-fig-rest-clean",
        "orchard-fig-clean",
        "orchard-hedge-key-clean",
        "orchard-hedge-index-clean",
        "orchard-hedge-clean",
        "orchard-sprout-void-clean",
        "orchard-sprout-key-clean",
        "orchard-sprout-clean",
        "orchard-coppice-undefined-clean",
        "orchard-coppice-deep-clean",
        "orchard-coppice-array-clean",
        "orchard-coppice-clean",
        "orchard-sapling-choice-clean",
        "orchard-sapling-declared-clean",
        "orchard-sapling-clean",
        "orchard-seedling-map-clean",
        "orchard-seedling-choice-clean",
        "orchard-seedling-declared-clean",
        "orchard-seedling-clean",
        "orchard-crop-alias-clean",
        "orchard-crop-block-clean",
        "orchard-crop-clean",
        "orchard-mode",
        "orchard-mode-clean",
        "orchard-mode-declared",
        "orchard-mode-function",
        "orchard-mode-wrapper",
        "orchard-mode-forward",
        "orchard-bloom-clean",
        "orchard-hoist-clean",
        "orchard-stem-clean",
        "orchard-stem-block-clean",
        "orchard-bud-clean",
        "orchard-bud-shadow",
        "orchard-grove-clean",
        "orchard-tier-clean",
        "orchard-tier-array-clean",
        "orchard-array",
        "orchard-array-clean",
        "orchard-picked-sibling",
        "orchard-picked-local-clean",
        "orchard-pick",
        "orchard-pick-clean",
        "orchard-pick-array",
        "orchard-pick-local-clean",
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
            clean["selected_tests"][0]["test_file"], "specs/pear.spec.ts",
            "{case}: {clean}"
        );
        assert!(navigation_warnings(&clean).is_empty(), "{case}: {clean}");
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
        "orchard-initializer",
        "orchard-finch-conditional",
        "orchard-common",
        "orchard-fallback",
        "orchard-member-env",
        "orchard-arm",
        "orchard-plover",
        "orchard-sumac-runtime",
        "orchard-sumac-alias",
        "orchard-rosehip-offset",
        "orchard-rosehip",
        "orchard-cottonwood-choice",
        "orchard-cottonwood-rest",
        "orchard-cottonwood",
        "orchard-hickory-alias",
        "orchard-hickory-key",
        "orchard-hickory",
        "orchard-acorn-nested",
        "orchard-acorn",
        "orchard-pearwood-nested",
        "orchard-pearwood-index",
        "orchard-pearwood",
        "orchard-loquat-forward",
        "orchard-loquat-destructured",
        "orchard-loquat-default",
        "orchard-loquat-offset",
        "orchard-loquat",
        "orchard-ash-rest",
        "orchard-ash-index",
        "orchard-ash",
        "orchard-elm-choice",
        "orchard-elm-key",
        "orchard-elm",
        "orchard-maple-deep",
        "orchard-maple-index",
        "orchard-maple",
        "orchard-willow-member",
        "orchard-willow-alias",
        "orchard-willow",
        "orchard-alder-choice",
        "orchard-alder-key",
        "orchard-alder",
        "orchard-damson-unknown",
        "orchard-damson-alias",
        "orchard-damson",
        "orchard-pluot-key",
        "orchard-pluot-dynamic",
        "orchard-pluot",
        "orchard-citrus-default",
        "orchard-citrus-tail",
        "orchard-citrus-key",
        "orchard-citrus",
        "orchard-rowan-dynamic",
        "orchard-rowan",
        "orchard-mulberry-map",
        "orchard-mulberry-rest",
        "orchard-mulberry-unknown",
        "orchard-mulberry",
        "orchard-vine-key",
        "orchard-vine-array",
        "orchard-vine",
        "orchard-quince-branch",
        "orchard-quince",
        "orchard-fern",
        "orchard-fig-default",
        "orchard-fig-rest",
        "orchard-fig",
        "orchard-hedge-key",
        "orchard-hedge-index",
        "orchard-hedge",
        "orchard-sprout-void",
        "orchard-sprout-key",
        "orchard-sprout",
        "orchard-coppice-undefined",
        "orchard-coppice-deep",
        "orchard-coppice-array",
        "orchard-coppice",
        "orchard-sapling-choice",
        "orchard-sapling-declared",
        "orchard-sapling",
        "orchard-seedling-map",
        "orchard-seedling-choice",
        "orchard-seedling-declared",
        "orchard-seedling",
        "orchard-crop-alias",
        "orchard-crop-block",
        "orchard-crop",
        "orchard-mode-conditional",
        "orchard-bloom",
        "orchard-bloom-inner",
        "orchard-bloom-arg",
        "orchard-hoist",
        "orchard-hoist-map",
        "orchard-stem",
        "orchard-stem-block",
        "orchard-bud",
        "orchard-bud-exit",
        "orchard-grove",
        "orchard-grove-inner",
        "orchard-tier",
        "orchard-tier-array",
        "orchard-tier-choice",
        "orchard-array-dynamic",
        "orchard-array-spread",
        "orchard-picked-write",
        "orchard-picked-local",
        "orchard-pick-local",
        "orchard-pick-shared",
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
        let warnings = navigation_warnings(&plan);
        assert_eq!(warnings.len(), 1, "{case}: {plan}");
        let warning = warnings[0];
        if case == "orchard-setting" {
            assert_eq!(warning["type"], "playwright-browser-setting-unreadable");
            assert_eq!(warning["file"], "playwright.config.ts");
            crate::cli_playwright_unread_settings_evidence::assert_standalone_location(&coverage, warning);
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
