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
            "specs/direct.spec.ts",
            "specs/inside.spec.ts",
            "specs/sibling.spec.ts"
        ])
    );
    assert_eq!(
        tests(photo),
        &serde_json::json!([
            "specs/environment.spec.ts",
            "specs/opaque.spec.ts",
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
                "plan",
                "playwright",
                "--changed-file",
                route,
                "--json",
            ],
        );
        assert_eq!(plan["fallback_triggered"], false);
        let selected = plan["selected_tests"].as_array().unwrap();
        for spec in tests(cart).as_array().unwrap().iter().chain(
            tests(photo)
                .as_array()
                .unwrap()
                .iter()
                .filter(|_| route == photo),
        ) {
            assert!(
                selected.iter().any(|entry| entry["test_file"] == *spec),
                "{spec} in {plan}"
            );
        }
        let warnings: Vec<_> = navigation_warnings(&plan)
            .into_iter()
            .map(|w| (w["file"].as_str().unwrap(), w["line"].as_u64().unwrap()))
            .collect();
        let mut expected = vec![
            ("specs/control.spec.ts", 5),
            ("specs/environment.spec.ts", 6),
            ("specs/opaque.spec.ts", 9),
        ];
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
