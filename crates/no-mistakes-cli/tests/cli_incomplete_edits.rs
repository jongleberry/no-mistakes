use serde_json::Value;
use std::path::PathBuf;
use std::process::Command;

fn run(case: &str, args: &[&str], format: &str, code: i32) -> (Value, String) {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/incomplete-edits")
        .join(case);
    let project = super::saved_fixture::materialize_path(&root);
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(args)
        .arg("--root")
        .arg(project.path())
        .args(["--format", format, "--lock-timeout", "0"])
        .output()
        .unwrap();
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert_eq!(output.status.code(), Some(code), "{args:?}: {stderr}");
    let report = if output.stdout.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&output.stdout).unwrap()
    };
    (report, stderr)
}

#[test]
fn incomplete_edits_preserve_recovered_imports_and_warn_about_missing_edges() {
    for case in ["clean", "recovered", "broken"] {
        for args in [["dependencies", "mix.ts"], ["dependents", "hue.ts"]] {
            let (report, stderr) = run(case, &args, "json", 0);
            assert_eq!(
                report["files"].as_array().unwrap().is_empty(),
                case == "broken",
                "{case} {args:?}: {report}"
            );
            if case == "clean" {
                assert_eq!(report["diagnostics"], serde_json::json!([]));
            } else {
                assert_eq!(report["diagnostics"][0]["kind"], "source-parse-error");
                assert_eq!(report["diagnostics"][0]["file"], "mix.ts");
                assert!(stderr.contains("warning: mix.ts"));
            }
        }
        let plan = ["tests", "plan", "vitest", "--changed-file", "hue.ts"];
        for (args, field) in [
            (plan.as_slice(), "selected_tests"),
            (&["impacted-checks", "hue.ts"], "checks"),
        ] {
            let (report, _) = run(case, args, "json", 0);
            // One of two tests stays within the default full-suite threshold.
            let rows = report[field].as_array().unwrap();
            assert_eq!(
                rows.len(),
                usize::from(case != "broken"),
                "{case} {args:?}: {report}"
            );
            if case != "broken" {
                let selected = if field == "checks" {
                    &rows[0]["files"][0]
                } else {
                    &rows[0]["test_file"]
                };
                assert_eq!(selected, "mix.test.ts");
            }
            assert_eq!(report["fallback_triggered"], false);
            if case == "clean" {
                assert_eq!(report["warnings"], serde_json::json!([]));
            } else {
                assert_eq!(report["warnings"][0]["file"], "mix.ts");
                assert_eq!(report["warnings"][0]["type"], "source-parse-error");
            }
            if case == "broken" {
                let (output, stderr) = run(case, args, "paths", 0);
                assert!(output.is_null());
                assert!(stderr.contains("warning: mix.ts"));
            }
        }
    }
}

#[test]
fn incomplete_edits_keep_valid_siblings_and_fail_the_request() {
    for (case, good, bad, name) in [
        ("broken", "hue.ts", "mix.ts", "hue"),
        ("javascript", "mist.js", "fog.js", "mist"),
    ] {
        let (report, stderr) = run(case, &["symbols", bad, good], "json", 2);
        assert_eq!(report["files"][0]["path"], good);
        assert_eq!(report["files"][0]["exports"][0]["name"], name);
        assert_eq!(report["unanalyzed"][0]["file"], bad);
        assert!(stderr.contains(bad));
        let (report, stderr) = run(case, &["symbols", bad], "json", 2);
        assert!(report.is_null());
        assert!(stderr.contains("syntax error"));
    }
}

#[test]
fn source_relationships_report_incomplete_edits_in_both_directions() {
    // Exercise each filter alone. Adding an ordinary import edge would mask
    // missing diagnostics for a relationship with its own source facts.
    for relationship in [
        "workspace",
        "route-import",
        "assertion-owner",
        "test",
        "route",
        "queue",
        "http",
        "process",
        "asset",
        "react",
        "resource",
        "trpc",
    ] {
        for (command, file) in [("dependencies", "palette.tsx"), ("dependents", "tint.ts")] {
            let args = [command, file, "--relationship", relationship];
            let (report, stderr) = run("relationships", &args, "json", 0);
            let gaps: Vec<_> = report["diagnostics"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|row| row["kind"] == "source-parse-error")
                .map(|row| row["file"].as_str().unwrap())
                .collect();
            assert_eq!(gaps, ["palette.tsx"], "{args:?}: {report}");
            assert!(
                stderr.contains("warning: palette.tsx"),
                "{args:?}: {stderr}"
            );
        }
    }
}

#[test]
fn unrelated_relationships_and_unreached_sources_stay_quiet() {
    for (command, relationship) in [
        ("dependents", "package"),
        ("dependents", "md"),
        ("dependents", "workflow"),
        ("dependencies", "workspace"),
    ] {
        let args = [command, "tint.ts", "--relationship", relationship];
        let (report, stderr) = run("relationships", &args, "json", 0);
        assert_eq!(report["diagnostics"], serde_json::json!([]), "{args:?}");
        assert!(!stderr.contains("palette.tsx"), "{args:?}: {stderr}");
    }
}

fn parse_error_files(report: &Value) -> Vec<&str> {
    report["warnings"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|warning| warning["type"] == "source-parse-error")
        .map(|warning| warning["file"].as_str().unwrap())
        .collect()
}

#[test]
fn native_plans_warn_on_broken_typescript_route_even_when_unreached() {
    for (framework, expected_test) in [
        ("swift", "swift/Tests/CatalogTests/CatalogTests.swift"),
        ("dotnet", "dotnet/CatalogTests.cs"),
    ] {
        let args = [
            "tests",
            "plan",
            framework,
            "--changed-file",
            "api/lib/catalog.ts",
        ];
        let (clean, _) = run("native-routes-clean", &args, "json", 0);
        assert!(
            clean["selected_tests"]
                .as_array()
                .unwrap()
                .iter()
                .any(|test| test["test_file"].as_str().unwrap() == expected_test),
            "{framework}: {clean:#}"
        );
        assert_eq!(clean["fallback_triggered"], false, "{framework}: {clean:#}");
        assert_eq!(
            parse_error_files(&clean),
            [] as [&str; 0],
            "{framework}: {clean:#}"
        );

        let (broken, _) = run("native-routes-broken", &args, "json", 0);
        assert_eq!(
            broken["selected_tests"],
            serde_json::json!([]),
            "{framework}: {broken:#}"
        );
        assert_eq!(
            broken["fallback_triggered"], false,
            "{framework}: {broken:#}"
        );
        assert_eq!(
            parse_error_files(&broken),
            ["api/routes/items.ts"],
            "{framework}: {broken:#}"
        );

        let (output, stderr) = run("native-routes-broken", &args, "paths", 0);
        assert!(output.is_null(), "{framework}: {output}");
        assert!(
            stderr.contains("warning: api/routes/items.ts"),
            "{framework}: {stderr}"
        );
    }

    let checks_args = ["impacted-checks", "api/lib/catalog.ts"];
    let (checks, _) = run("native-routes-broken", &checks_args, "json", 0);
    assert_eq!(checks["checks"], serde_json::json!([]), "{checks:#}");
    assert_eq!(checks["fallback_triggered"], false, "{checks:#}");
    assert_eq!(
        parse_error_files(&checks),
        ["api/routes/items.ts"],
        "{checks:#}"
    );
    let (output, stderr) = run("native-routes-broken", &checks_args, "paths", 0);
    assert!(output.is_null(), "{output}");
    assert!(stderr.contains("warning: api/routes/items.ts"), "{stderr}");
}

#[test]
fn isolated_native_plans_stay_quiet_about_unrelated_broken_typescript() {
    for (framework, changed, expected_test) in [
        ("cargo", "src/lib.rs", "tests/calc.rs"),
        (
            "swift",
            "swift/Sources/Calc/Calc.swift",
            "swift/Tests/CalcTests/CalcTests.swift",
        ),
        ("dotnet", "dotnet/CalcTests.cs", "dotnet/CalcTests.cs"),
    ] {
        let args = [
            "tests",
            "plan",
            framework,
            "--full-suite-threshold=off",
            "--changed-file",
            changed,
        ];
        let (report, stderr) = run("native-isolated", &args, "json", 0);
        assert!(
            report["selected_tests"]
                .as_array()
                .unwrap()
                .iter()
                .any(|test| test["test_file"].as_str().unwrap() == expected_test),
            "{framework}: {report:#}"
        );
        assert_eq!(
            parse_error_files(&report),
            [] as [&str; 0],
            "{framework}: {report:#}"
        );
        assert!(!stderr.contains("web/broken.ts"), "{framework}: {stderr}");
    }
}

#[test]
fn native_route_warning_distinguishes_broken_clients_from_no_http() {
    for framework in ["swift", "dotnet"] {
        let args = [
            "tests",
            "plan",
            framework,
            "--changed-file",
            "api/lib/catalog.ts",
        ];
        for (case, expected) in [
            ("native-client-broken", &["api/routes/items.ts"][..]),
            ("native-no-http", &[][..]),
        ] {
            let (plan, _) = run(case, &args, "json", 0);
            assert_eq!(
                parse_error_files(&plan),
                expected,
                "{case} {framework}: {plan}"
            );
            assert_eq!(plan["selected_tests"], serde_json::json!([]), "{plan}");
            assert_eq!(plan["fallback_triggered"], false, "{plan}");
        }
    }
}
