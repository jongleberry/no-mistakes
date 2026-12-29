// no-mistakes-disable-file test-correspondence: CLI subprocess test exercises the compiled no-mistakes binary
use super::super::{navigation_warnings, report_for, report_status};

#[test]
fn extended_and_overridden_relative_visits_follow_the_effective_page() {
    let case = "playwright-extended-relative";
    let check = report_status(case, &["playwright", "check", "--json"], 1);
    let warnings = check["warnings"].as_array().unwrap();
    let uncertain = [
        "conditionalOverride",
        "contextTest",
        "custom",
        "dynamic",
        "environment",
        "factoryMade",
        "inlineMerge",
        "isolated",
        "namespaceCustom",
        "spreadReplacement",
        "unsafeMerge",
        "wrongCallback",
    ];
    assert_eq!(warnings.len(), uncertain.len(), "{warnings:?}");
    for spec in uncertain {
        assert!(
            warnings
                .iter()
                .any(|w| w.as_str().unwrap().contains(&format!("/{spec}.spec.ts:"))),
            "{warnings:?}"
        );
    }
    for (base, names) in [
        (
            "photo",
            &[
                "both",
                "chain",
                "describe",
                "empty",
                "isolated",
                "local",
                "merged",
                "namespaceBase",
                "native",
                "root",
                "test",
                "user",
            ][..],
        ),
        (
            "cart",
            &[
                "callback",
                "cast",
                "constant",
                "describe",
                "dynamicOverride",
                "layer",
                "literal",
                "localOverride",
                "satisfies",
                "string",
            ][..],
        ),
    ] {
        let plan = check_route_and_plan(case, &check, base, names, &uncertain);
        assert!(
            plan["selected_tests"]
                .as_array()
                .unwrap()
                .iter()
                .any(|t| t["test_file"] == "specs/conditionalOverride.spec.ts"),
            "conditionalOverride in {base} {plan}"
        );
    }
}

#[test]
fn suite_resolution_follows_unique_stars_and_warns_on_unresolved_receivers() {
    let case = "playwright-suite-resolution";
    let check = report_status(case, &["playwright", "check", "--json"], 1);
    let warnings = check["warnings"].as_array().unwrap();
    let uncertain = [
        "conflict", "default", "direct", "factory", "missing", "options", "package",
    ];
    assert_eq!(warnings.len(), uncertain.len(), "{check}");
    for name in uncertain {
        let label = if name == "options" {
            "unknown.use"
        } else {
            "the fixture chain for test"
        };
        assert!(
            warnings.iter().any(|w| {
                let warning = w.as_str().unwrap();
                warning.starts_with(&format!("specs/{name}.spec.ts:")) && warning.contains(label)
            }),
            "{name} in {check}"
        );
    }
    for (base, names) in [
        ("cart", ["barrel", "diamond", "late"]),
        ("photo", ["explicit", "native", "spread"]),
    ] {
        check_route_and_plan(case, &check, base, &names, &uncertain);
    }
}

fn check_route_and_plan(
    case: &str,
    check: &serde_json::Value,
    base: &str,
    names: &[&str],
    uncertain: &[&str],
) -> serde_json::Value {
    let page = format!("app/{base}/tools/page.tsx");
    let route = check["routes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["file"] == page)
        .unwrap();
    let expected: Vec<_> = names
        .iter()
        .map(|name| format!("specs/{name}.spec.ts"))
        .collect();
    assert_eq!(route["tests"], serde_json::json!(expected));
    let plan = report_for(
        case,
        &[
            "tests",
            "plan", "playwright",
            "--full-suite-threshold=off",
            "--changed-file",
            &page,
            "--json",
        ],
    );
    assert_eq!(plan["fallback_triggered"], false);
    for spec in expected {
        assert!(
            plan["selected_tests"]
                .as_array()
                .unwrap()
                .iter()
                .any(|t| t["test_file"] == spec),
            "{spec} in {plan}"
        );
    }
    for name in uncertain {
        assert!(
            navigation_warnings(&plan)
                .iter()
                .any(|w| w["file"] == format!("specs/{name}.spec.ts")),
            "{name} in {plan}"
        );
    }
    plan
}

#[test]
fn merge_tests_do_not_reapply_shared_fixture_layers() {
    let case = "playwright-merge-layer-identity";
    let check = report_status(case, &["playwright", "check", "--json"], 0);
    assert!(
        check["warnings"].as_array().is_none_or(|w| w.is_empty()),
        "{check}"
    );
    // A second merge must still recognize the shared parent of the factory result.
    let cart = check["routes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|route| route["route"] == "/cart/tools")
        .unwrap();
    let factory_tests: Vec<_> = cart["testsDetail"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|test| test["file"] == "specs/factoryMerge.spec.ts")
        .map(|test| test["name"].as_str().unwrap())
        .collect();
    assert_eq!(
        factory_tests,
        ["factory merge", "shared parent again"],
        "{check}"
    );
    for (base, names) in [
        (
            "cart",
            &[
                "childBeforeParent",
                "childOnly",
                "factoryMerge",
                "independentPhotoThenCart",
                "objectChildBeforeParent",
                "parentBeforeChild",
            ][..],
        ),
        (
            "photo",
            &["extendedParentBeforeChild", "independentCartThenPhoto"][..],
        ),
    ] {
        let page = format!("app/{base}/tools/page.tsx");
        let expected: Vec<_> = names
            .iter()
            .map(|name| format!("specs/{name}.spec.ts"))
            .collect();
        let route = check["routes"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["file"] == page)
            .unwrap();
        assert_eq!(route["tests"], serde_json::json!(expected), "{check}");
        let plan = report_for(
            case,
            &[
                "tests",
                "plan", "playwright",
                "--full-suite-threshold=off",
                "--changed-file",
                &page,
                "--json",
            ],
        );
        let actual: Vec<_> = plan["selected_tests"]
            .as_array()
            .unwrap()
            .iter()
            .map(|test| test["test_file"].as_str().unwrap().to_owned())
            .collect();
        assert_eq!(actual, expected, "{plan}");
        assert_eq!(plan["fallback_triggered"], false, "{plan}");
        assert!(
            plan["warnings"].as_array().is_none_or(|warnings| {
                warnings.iter().all(|warning| {
                    !warning["message"]
                        .as_str()
                        .unwrap()
                        .contains("Cannot determine whether")
                })
            }),
            "{plan}"
        );
    }
}

#[test]
fn suite_choices_keep_readable_destinations_without_claiming_coverage() {
    let case = "playwright-suite-choices";
    let check = report_status(case, &["playwright", "check", "--json"], 1);
    let optional = [
        "call",
        "empty",
        "false",
        "held",
        "helper",
        "indexed",
        "null",
        "spreadChoice",
        "undefined",
        "unknownBase",
    ];
    // The merged child supplies photo, the spread can set cart, and the
    // optional arm keeps home. The mixed indexed arm may also inherit.
    let photo = ["imported", "layered", "local", "mixed"];
    let uncertain = [optional.as_slice(), &photo, &["computed", "computedSpread"]].concat();
    let warnings = check["warnings"].as_array().unwrap();
    assert_eq!(warnings.len(), uncertain.len(), "{check}");
    for name in &uncertain {
        assert!(warnings.iter().any(|warning| warning
            .as_str()
            .unwrap()
            .starts_with(&format!("specs/{name}.spec.ts:"))));
    }
    // Imported choices already retain the project candidate. A static choice
    // between two known bases must not add an unrelated project destination.
    let home = [optional.as_slice(), &["imported", "layered", "mixed"]].concat();
    let cart = [uncertain.as_slice(), &["literal", "spread"]].concat();
    for (base, covered, selected) in [
        ("cart", &["literal", "spread"][..], cart.as_slice()),
        ("photo", &[], photo.as_slice()),
        ("home", &[], home.as_slice()),
    ] {
        let plan = check_route_and_plan(case, &check, base, covered, &uncertain);
        let actual: Vec<_> = plan["selected_tests"]
            .as_array()
            .unwrap()
            .iter()
            .map(|test| test["test_file"].as_str().unwrap())
            .collect();
        let mut expected: Vec<_> = selected
            .iter()
            .map(|name| format!("specs/{name}.spec.ts"))
            .collect();
        expected.sort_unstable();
        assert_eq!(actual, expected, "{base}");
    }
}

#[test]
fn suite_choices_select_the_project_page_when_the_other_arm_inherits() {
    for (case, specs) in [
        ("playwright-use-guards", &["branch", "held-branch"][..]),
        (
            "playwright-use-matrix",
            &[
                "receiver-default-conditional-base",
                "receiver-local-conditional-base",
                "source-conditional-base-named",
            ],
        ),
    ] {
        let plan = report_for(
            case,
            &[
                "tests",
                "plan",
                "playwright",
                "--changed-file",
                "app/photo/tools/page.tsx",
                "--json",
            ],
        );
        assert_eq!(plan["fallback_triggered"], false);
        let selected = plan["selected_tests"].as_array().unwrap();
        for spec in specs {
            assert!(
                selected
                    .iter()
                    .any(|test| test["test_file"] == format!("specs/{spec}.spec.ts")),
                "{case} omitted {spec}"
            );
        }
    }
}

#[test]
fn suite_choice_order_matrix() {
    // Local before/after/alone, then imported before/after/alone. The sibling
    // literal is photo. The peer for ||, ?? and object is photo (locale for
    // none). H/P/C name home, photo and cart. ? warns without coverage.
    // P+H credits only photo but preserves the imported project plan fallback.
    let rows = [
        ("and", "none", ["P", "P", "H", "P", "P", "H"]),
        ("and", "same", ["P", "P", "?HP", "P", "P", "?HP"]),
        ("and", "different", ["P", "?CP", "?CH", "P", "?CP", "?CH"]),
        ("and", "dynamic", ["P", "?HP", "?H", "P", "?HP", "?H"]),
        ("or", "none", ["P", "P", "H", "P", "P", "H"]),
        ("or", "same", ["P", "P", "P", "P", "P", "P+H"]),
        ("or", "different", ["P", "?CP", "?CP", "P", "?CP", "?CHP"]),
        ("or", "dynamic", ["P", "?HP", "?HP", "P", "?HP", "?HP"]),
        ("nullish", "none", ["P", "P", "H", "P", "P", "H"]),
        ("nullish", "same", ["P", "P", "P", "P", "P", "P+H"]),
        (
            "nullish",
            "different",
            ["P", "?CP", "?CP", "P", "?CP", "?CHP"],
        ),
        ("nullish", "dynamic", ["P", "?HP", "?HP", "P", "?HP", "?HP"]),
        ("object", "none", ["P", "P", "H", "P", "P", "H"]),
        ("object", "same", ["P", "P", "P", "P", "P", "P+H"]),
        (
            "object",
            "different",
            ["P", "?CP", "?CP", "P", "?CP", "?CHP"],
        ),
        ("object", "dynamic", ["P", "?HP", "?HP", "P", "?HP", "?HP"]),
        ("false", "none", ["P", "P", "H", "P", "P", "H"]),
        ("false", "same", ["P", "P", "?HP", "P", "P", "?HP"]),
        ("false", "different", ["P", "?CP", "?CH", "P", "?CP", "?CH"]),
        ("false", "dynamic", ["P", "?HP", "?H", "P", "?HP", "?H"]),
        ("undefined", "none", ["P", "P", "H", "P", "P", "H"]),
        ("undefined", "same", ["P", "P", "?HP", "P", "P", "?HP"]),
        (
            "undefined",
            "different",
            ["P", "?CP", "?CH", "P", "?CP", "?CH"],
        ),
        ("undefined", "dynamic", ["P", "?HP", "?H", "P", "?HP", "?H"]),
        ("empty", "none", ["P", "P", "H", "P", "P", "H"]),
        ("empty", "same", ["P", "P", "?HP", "P", "P", "?HP"]),
        ("empty", "different", ["P", "?CP", "?CH", "P", "?CP", "?CH"]),
        ("empty", "dynamic", ["P", "?HP", "?H", "P", "?HP", "?H"]),
    ];
    let mut expected = Vec::new();
    for (form, supply, outcomes) in rows {
        for (source, cells) in ["local", "imported"]
            .into_iter()
            .zip(outcomes.as_chunks::<3>().0)
        {
            for (position, outcome) in ["before", "after", "alone"].into_iter().zip(cells) {
                expected.push((format!("{source}-{form}-{supply}-{position}"), *outcome));
            }
        }
    }
    assert_eq!(expected.len(), 168);
    check_choice_outcomes("playwright-choice-order", expected);
}

fn check_choice_outcomes(case: &str, mut cases: Vec<(String, &str)>) {
    cases.sort_unstable();
    let check = report_status(case, &["playwright", "check", "--json"], 1);
    let warnings = check["warnings"].as_array().unwrap();
    let uncertain: Vec<_> = cases
        .iter()
        .filter(|(_, result)| result.starts_with('?'))
        .map(|(name, _)| name.as_str())
        .collect();
    assert_eq!(warnings.len(), uncertain.len(), "{case}");
    for name in &uncertain {
        let prefix = format!("specs/{name}.spec.ts:");
        assert!(
            warnings
                .iter()
                .any(|warning| warning.as_str().unwrap().starts_with(&prefix)),
            "{name}"
        );
    }
    for (page, id) in [("cart", 'C'), ("home", 'H'), ("photo", 'P')] {
        let covered: Vec<_> = cases
            .iter()
            .filter(|(_, result)| result.starts_with(id))
            .map(|(name, _)| name.as_str())
            .collect();
        let plan = check_route_and_plan(case, &check, page, &covered, &uncertain);
        let actual: Vec<_> = plan["selected_tests"]
            .as_array()
            .unwrap()
            .iter()
            .map(|test| test["test_file"].as_str().unwrap())
            .collect();
        let expected: Vec<_> = cases
            .iter()
            .filter(|(_, result)| result.contains(id))
            .map(|(name, _)| format!("specs/{name}.spec.ts"))
            .collect();
        assert_eq!(actual, expected, "{case} {page}");
    }
}

#[test]
fn suite_choice_nested_spreads_and_deleted_imports() {
    let cases = [
        ("computedChoice", "?P"),
        ("deleted", "?CHP"),
        ("falseNullish", "?HP"),
        ("nestedChoice", "P"),
        ("nestedGuard", "P"),
        ("objectFallback", "?HP"),
        ("reviewGuard", "P"),
        ("sameDynamic", "?H"),
    ];
    check_choice_outcomes(
        "playwright-choice-review",
        cases
            .into_iter()
            .map(|(name, expected)| (name.to_owned(), expected))
            .collect(),
    );
}

#[path = "cli_test_plan_playwright_written_layers.rs"]
mod written_layers;
