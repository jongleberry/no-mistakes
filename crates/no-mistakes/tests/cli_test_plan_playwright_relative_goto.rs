// no-mistakes-disable-file test-correspondence: CLI subprocess test exercises the compiled no-mistakes binary
use crate::common::{fixture, run, stdout};
use serde_json::Value;

fn report(args: &[&str]) -> Value {
    let root = fixture("playwright-relative-goto");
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
        ("app/café/page.tsx", vec!["specs/unicode.spec.ts"]),
    ] {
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
            "specs/extended.spec.ts",
            "specs/unknown.spec.ts",
            "specs/spread.spec.ts",
            "specs/context.spec.ts",
            "specs/browser.spec.ts",
        ] {
            assert!(
                plan["warnings"].as_array().unwrap().iter().any(|warning| {
                    warning["type"] == "playwright-navigation-unresolved" && warning["file"] == spec
                }),
                "{plan}"
            );
        }
    }
}
