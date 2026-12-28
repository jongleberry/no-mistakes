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
                "both", "chain", "describe", "empty", "isolated", "local", "merged",
                "namespaceBase", "native", "root", "test", "user",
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
