// no-mistakes-disable-file test-correspondence: CLI subprocess test exercises the compiled no-mistakes binary
use crate::common::{run, stdout};

#[test]
fn imported_visits_keep_the_calling_test_and_skip_policy() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/playwright/tern-helper");
    let query = |args: &[&str]| {
        let mut cmd = args.to_vec();
        cmd.extend(["--root", root.to_str().unwrap(), "--json"]);
        let output = run(&cmd);
        assert!(output.status.success(), "{output:?}");
        serde_json::from_str::<serde_json::Value>(&stdout(&output)).unwrap()
    };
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
    assert_eq!(query(&["check"])["rules"], serde_json::json!([]));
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
            "plan",
            "playwright",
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
            "plan",
            "playwright",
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
