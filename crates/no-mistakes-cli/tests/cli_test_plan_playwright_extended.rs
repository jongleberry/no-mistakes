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
