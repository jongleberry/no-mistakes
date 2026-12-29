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
fn third_module_writes_keep_imported_fixture_specs_without_route_credit() {
    let case = "playwright-imported-writes";
    let check = report_status(case, &["playwright", "check", "--json"], 1);
    let uncertain = ["changed", "photo"];
    assert_eq!(check["warnings"].as_array().unwrap().len(), 2, "{check}");
    check_route_and_plan(
        case,
        &check,
        "photo",
        &["isolated", "stable", "unchanged"],
        &uncertain,
    );
    let plan = check_route_and_plan(case, &check, "cart", &[], &uncertain);
    assert_selection(&plan, &["changed", "photo"]);
}

fn assert_selection(plan: &serde_json::Value, names: &[&str]) {
    let mut selected: Vec<_> = plan["selected_tests"]
        .as_array()
        .unwrap()
        .iter()
        .map(|test| test["test_file"].as_str().unwrap())
        .collect();
    selected.sort_unstable();
    let expected: Vec<_> = names
        .iter()
        .map(|name| format!("specs/{name}.spec.ts"))
        .collect();
    assert_eq!(selected, expected, "{plan}");
}

#[test]
fn third_module_writes_preserve_layer_candidates_until_a_literal_settles_the_base() {
    let case = "playwright-written-layers";
    let check = report_status(case, &["playwright", "check", "--json"], 1);
    let uncertain = ["bothWritten", "mergedWrittenLast", "writtenLast"];
    let settled = ["literalLast", "mergedLiteralLast"];
    let warnings = check["warnings"].as_array().unwrap();
    assert_eq!(warnings.len(), uncertain.len(), "{check}");
    for name in uncertain {
        assert!(
            warnings.iter().any(|warning| warning
                .as_str()
                .unwrap()
                .starts_with(&format!("specs/{name}.spec.ts:"))),
            "{warnings:?}"
        );
    }
    for (base, selected) in [
        ("home", &uncertain[1..]),
        ("photo", &uncertain[..]),
        ("cart", &uncertain[..]),
        ("account", &uncertain[..1]),
        ("orders", &uncertain[..1]),
        ("checkout", &settled[..]),
    ] {
        let covered = if base == "checkout" {
            &settled[..]
        } else {
            &[]
        };
        let plan = check_route_and_plan(case, &check, base, covered, &uncertain);
        assert_selection(&plan, selected);
    }
}

#[test]
fn later_base_settles_the_url_but_cannot_restore_a_written_page() {
    let case = "playwright-page-writes";
    let check = report_status(case, &["playwright", "check", "--json"], 1);
    let uncertain = ["localPage", "localUnknown", "remotePage", "remoteUnknown"];
    let warnings = check["warnings"].as_array().unwrap();
    assert_eq!(warnings.len(), uncertain.len(), "{check}");
    for name in uncertain {
        assert!(
            warnings.iter().any(|w| w
                .as_str()
                .unwrap()
                .starts_with(&format!("specs/{name}.spec.ts:"))),
            "{warnings:?}"
        );
    }
    let plan = check_route_and_plan(
        case,
        &check,
        "checkout",
        &["localBase", "remoteBase"],
        &uncertain,
    );
    assert_selection(
        &plan,
        &[
            "localBase",
            "localPage",
            "localUnknown",
            "remoteBase",
            "remotePage",
            "remoteUnknown",
        ],
    );
}
