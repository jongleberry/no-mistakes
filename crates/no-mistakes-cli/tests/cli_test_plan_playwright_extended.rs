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
            "plan",
            "playwright",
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
    for (base, names) in [
        (
            "cart",
            &[
                "childBeforeParent",
                "childOnly",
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
                "plan",
                "playwright",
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
