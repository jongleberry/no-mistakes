// no-mistakes-disable-file test-correspondence: CLI subprocess test exercises the compiled no-mistakes binary
use crate::common::{run, stdout};

fn visits(fixture: &str) -> impl Fn(&[&str]) -> serde_json::Value {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/playwright")
        .join(fixture);
    move |args: &[&str]| {
        let mut cmd = args.to_vec();
        cmd.extend(["--root", root.to_str().unwrap(), "--json"]);
        let output = run(&cmd);
        if args != ["check"] {
            assert!(output.status.success(), "{output:?}");
        }
        serde_json::from_str::<serde_json::Value>(&stdout(&output)).unwrap()
    }
}

#[test]
fn imported_visits_keep_the_calling_test_and_skip_policy() {
    let query = visits("tern-helper");
    let edges = query(&["playwright", "edges"]);
    let edges = edges["edges"].as_array().unwrap();
    assert_eq!(edges.len(), 3, "{edges:?}");
    for (test, route) in [
        ("nest", "/nest"),
        ("roost", "/roost"),
        ("open aviary", "/roost"),
    ] {
        assert!(edges
            .iter()
            .any(|e| e["testName"] == test && e["route"] == route));
    }
    let related = query(&["playwright", "related", "app/roost/page.tsx"]);
    assert_eq!(
        related["tests"],
        serde_json::json!(["e2e/object.spec.ts", "e2e/tern.spec.ts"])
    );
    let rules = query(&["check"])["rules"].clone();
    insta::assert_snapshot!(serde_json::to_string_pretty(&rules).unwrap());
}

#[test]
fn imported_visits_across_barrels_and_suites() {
    let query = visits("tern-visits");
    let edges = query(&["playwright", "edges"]);
    let inventory = query(&["playwright", "tests"]);
    let tests = inventory["tests"].as_array().unwrap();
    let edges = edges["edges"].as_array().unwrap();
    assert_eq!(tests.len(), 11, "{tests:?}");
    assert_eq!(edges.len(), 14, "{edges:?}");
    for name in [
        "stored", "field", "assigned", "second", "barrel", "renamed", "nested",
    ] {
        let route = format!("/{name}");
        let test = tests.iter().find(|t| t["name"] == name).unwrap();
        assert_eq!(test["routes"], serde_json::json!([route]));
        assert!(edges
            .iter()
            .any(|e| e["testName"] == name && e["route"] == route));
        let related = query(&["playwright", "related", &format!("app/{name}/page.tsx")]);
        assert_eq!(related["tests"], serde_json::json!(["e2e/visits.spec.ts"]));
    }
    let tour = tests.iter().find(|t| t["name"] == "tour").unwrap();
    assert_eq!(tour["routes"], serde_json::json!(["/field", "/stored"]));
    let partial = tests.iter().find(|t| t["name"] == "partial").unwrap();
    assert_eq!(partial["routes"], serde_json::json!(["/stored"]));
    let combined = tests.iter().find(|t| t["name"] == "combined").unwrap();
    assert_eq!(combined["describePath"], serde_json::json!(["suite"]));
    assert_eq!(
        combined["routes"],
        serde_json::json!(["/assigned", "/renamed", "/second"])
    );
    assert_eq!(
        query(&["playwright", "related", "app/uncertain/page.tsx"])["tests"],
        serde_json::json!([])
    );
    let rules = query(&["check"])["rules"].clone();
    insta::assert_snapshot!(serde_json::to_string_pretty(&rules).unwrap());
}

#[test]
fn playwright_helper_precision() {
    let root = crate::common::fixture("playwright-helper-precision");
    let mut results = String::new();
    for name in [
        "alias",
        "arrow",
        "default",
        "default-arrow",
        "export-arrow",
        "getter",
        "import-getter",
        "mutate",
        "named",
        "object",
        "override",
        "pattern",
        "read",
        "redeclare",
        "redeclaration",
        "rest",
        "shadow-log",
        "side-effect",
        "stable",
        "unused",
        "write",
    ] {
        let dir = root.parent().unwrap().join(name);
        let output = run(&[
            "tests",
            "plan", "playwright",
            "--full-suite-threshold=off",
            "--root",
            dir.to_str().unwrap(),
            "--changed-file",
            "browser/a.spec.ts",
            "--format",
            "json",
        ]);
        assert!(
            output.status.success(),
            "{name}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        let report: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
        let fallback = report["fallback_triggered"].as_bool().unwrap();
        assert!(
            fallback || report["selected_tests"][0]["test_file"] == "browser/a.spec.ts",
            "{name}"
        );
        use std::fmt::Write;
        writeln!(
            results,
            "{name} file={} project={} fallback={fallback} warnings={}",
            report["selected_tests"][0]["test_file"],
            report["execution_targets"][0]["project"],
            report["warnings"].as_array().unwrap().len()
        )
        .unwrap();
    }
    insta::assert_snapshot!(results);
}

#[test]
fn playwright_review_precision() {
    let root = crate::common::fixture("playwright-review-precision");
    let mut results = String::new();
    for (name, expect_fallback) in [
        ("star", true),
        ("star-erased", false),
        ("star-erased-ambient-global", false),
        ("star-default-function", true),
        ("star-hoisted-var", true),
        ("star-ambient-global-hoisted-var", true),
        ("for-in", true),
        ("for-of", true),
    ] {
        let dir = root.parent().unwrap().join(name);
        let output = run(&[
            "tests",
            "plan", "playwright",
            "--full-suite-threshold=off",
            "--root",
            dir.to_str().unwrap(),
            "--changed-file",
            "browser/a.spec.ts",
            "--format",
            "json",
        ]);
        assert!(
            output.status.success(),
            "{name}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        let report: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
        assert_eq!(
            report["fallback_triggered"], expect_fallback,
            "{name}: {report}"
        );
        use std::fmt::Write;
        writeln!(
            results,
            "{name} fallback={} targets={} warnings={}",
            report["fallback_triggered"], report["execution_targets"], report["warnings"]
        )
        .unwrap();
    }
    insta::assert_snapshot!(results);
}

fn visit_leftovers_lines(target: &str) -> Vec<u64> {
    let report = visits("visit-leftovers")(&["check"]);
    report["rules"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|rule| rule["target"] == target)
        .map(|rule| {
            assert!(rule["message"]
                .as_str()
                .unwrap()
                .contains("is unanalyzable"));
            rule["line"].as_u64().unwrap()
        })
        .collect()
}

#[test]
fn visit_leftovers_control_flow() {
    assert_eq!(
        visit_leftovers_lines("visit"),
        [5, 6, 7, 8, 9, 11, 13, 15, 19, 22]
    );
}

#[test]
fn visit_leftovers_masked_method() {
    let report = visits("visit-leftovers")(&["playwright", "edges"]);
    assert!(!report["edges"]
        .as_array()
        .unwrap()
        .iter()
        .any(|edge| edge["testName"] == "masked"));
    assert_eq!(visit_leftovers_lines("Masked"), [26]);
}

#[test]
fn visit_leftovers_computed_navigation() {
    assert_eq!(visit_leftovers_lines("partial"), [29]);
}

#[test]
fn visit_leftovers_export_lists_and_proven_prefix() {
    let report = visits("visit-leftovers")(&["playwright", "edges"]);
    let mut names: Vec<_> = report["edges"]
        .as_array()
        .unwrap()
        .iter()
        .map(|edge| {
            assert_eq!(edge["route"], "/stored");
            edge["testName"].as_str().unwrap()
        })
        .collect();
    names.sort_unstable();
    assert_eq!(
        names,
        ["alias", "class", "declared", "local", "partial", "renamed"]
    );
}

#[test]
fn visit_leftovers_diagnostics() {
    let rules = visits("visit-leftovers")(&["check"])["rules"].clone();
    insta::assert_snapshot!(serde_json::to_string_pretty(&rules).unwrap());
}

#[test]
fn labeled_and_factory_visits_report_only_possible_navigation() {
    let query = visits("visit-bindings");
    let edges = query(&["playwright", "edges"]);
    let edges = edges["edges"].as_array().unwrap();
    assert_eq!(edges.len(), 1, "{edges:?}");
    assert_eq!(edges[0]["testName"], "standalone label");
    assert_eq!(edges[0]["route"], "/roost");
    let rules = query(&["check"])["rules"].clone();
    insta::assert_snapshot!(serde_json::to_string_pretty(&rules).unwrap());
}

#[test]
fn configured_navigation_reads_arguments_before_the_package_boundary() {
    let query = visits("package-navigation");
    for (changed, expected) in [
        (
            "app/settings/page.tsx",
            &[
                "tests/pw/dotted.spec.mts",
                "tests/pw/goto.spec.mts",
                "tests/pw/literal.spec.mts",
                "tests/pw/local.spec.mts",
                "tests/pw/loop.spec.mts",
                "tests/pw/mixed.spec.mts",
                "tests/pw/module.spec.mts",
                "tests/pw/relative.spec.mts",
                "tests/pw/template.spec.mts",
                "tests/pw/wrapped.spec.mts",
            ][..],
        ),
        (
            "app/profile/page.tsx",
            &[
                "tests/pw/api.spec.mts",
                "tests/pw/controls.spec.mts",
                "tests/pw/loop.spec.mts",
                "tests/pw/mixed.spec.mts",
                "tests/pw/other.spec.mts",
                "tests/pw/overrides.spec.mts",
                "tests/pw/template-arguments.spec.mts",
                "tests/pw/unknown.spec.mts",
                "tests/pw/unreadable.spec.mts",
            ][..],
        ),
    ] {
        let plan = query(&[
            "tests",
            "plan",
            "playwright",
            "--full-suite-threshold=off",
            "--changed-file",
            changed,
        ]);
        let selected: Vec<_> = plan["selected_tests"]
            .as_array()
            .unwrap()
            .iter()
            .map(|test| test["test_file"].as_str().unwrap())
            .collect();
        assert_eq!(selected, expected, "{changed}: {plan}");
        assert_eq!(plan["fallback_triggered"], false);
        let warnings = plan["warnings"].as_array().unwrap();
        assert_eq!(warnings.len(), 2, "{changed}: {plan}");
        for (warning, line) in warnings.iter().zip([5, 6]) {
            assert_eq!(warning["type"], "playwright-navigation-unresolved");
            assert_eq!(warning["file"], "tests/pw/dynamic.spec.mts");
            assert_eq!(warning["line"], line);
        }
        let message = warnings[0]["message"].as_str().unwrap();
        if changed == "app/settings/page.tsx" {
            for (spec, lines) in [
                ("dynamic", 5..=5),
                ("overrides", 64..=64),
                ("template-arguments", 14..=14),
                ("unknown", 5..=12),
                ("unreadable", 5..=6),
            ] {
                for line in lines {
                    assert!(
                        message.contains(&format!("tests/pw/{spec}.spec.mts:{line}")),
                        "{message}"
                    );
                }
            }
        } else {
            assert!(!message.contains("unknown.spec.mts"));
        }
    }

    let direct = query(&[
        "tests",
        "plan",
        "playwright",
        "--full-suite-threshold=off",
        "--changed-file",
        "tests/pw/dynamic.spec.mts",
    ]);
    assert_eq!(direct["warnings"], serde_json::json!([]));
}

#[test]
fn configured_navigation_uses_only_the_declared_destination() {
    let query = visits("indexed-navigation");
    for page in ["red", "blue"] {
        let plan = query(&[
            "tests",
            "plan",
            "playwright",
            "--full-suite-threshold=off",
            "--changed-file",
            &format!("app/{page}/page.tsx"),
        ]);
        let selected = plan["selected_tests"].as_array().unwrap();
        assert_eq!(selected.len(), usize::from(page == "red"), "{plan}");
        if page == "red" {
            assert_eq!(selected[0]["test_file"], "tests/pw/readable.spec.mts");
        }
        let warnings = plan["warnings"].as_array().unwrap();
        assert_eq!(warnings.len(), 3, "{plan}");
        assert_eq!(warnings[0]["line"], 5);
        assert_eq!(warnings[1]["line"], 6);
        assert_eq!(warnings[2]["line"], 7);
        assert!(warnings[0]["message"]
            .as_str()
            .unwrap()
            .contains("runtime.spec.mts:6"));
        assert_eq!(plan["fallback_triggered"], false);
    }
}

#[test]
fn native_goto_keeps_specs_with_indexed_helpers() {
    let query = visits("native-goto/fixture");
    for page in ["red", "blue"] {
        let plan = query(&[
            "tests",
            "plan",
            "playwright",
            "--full-suite-threshold=off",
            "--changed-file",
            &format!("app/{page}/page.tsx"),
        ]);
        let files: Vec<_> = plan["selected_tests"]
            .as_array()
            .unwrap()
            .iter()
            .map(|test| test["test_file"].as_str().unwrap())
            .collect();
        if page == "red" {
            assert_eq!(
                files,
                [
                    "tests/pw/alias.spec.mts",
                    "tests/pw/external.spec.mts",
                    "tests/pw/helpers.spec.mts",
                    "tests/pw/popup.spec.mts"
                ]
            );
        } else {
            assert!(files.is_empty(), "{plan}");
        }
        assert_eq!(plan["fallback_triggered"], false);
    }
}
