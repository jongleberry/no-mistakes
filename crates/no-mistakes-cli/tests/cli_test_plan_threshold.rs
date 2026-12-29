// no-mistakes-disable-file test-correspondence: CLI subprocess tests exercise the compiled no-mistakes binary.
use crate::common::run;
use serde_json::Value;
use std::path::PathBuf;

fn invoke(framework: &[&str], changed: &str, extra: &[&str]) -> std::process::Output {
    let root =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../test-cases/test-plan/threshold");
    let mut args = vec!["tests", "plan"];
    args.extend_from_slice(framework);
    args.extend(["--root", root.to_str().unwrap(), "--changed-file", changed]);
    args.extend_from_slice(extra);
    run(&args)
}

fn plan(framework: &[&str], changed: &str, extra: &[&str]) -> Vec<u8> {
    let result = invoke(framework, changed, extra);
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    result.stdout
}

#[test]
fn threshold_preserves_exact_boundary_and_disabled_bytes() {
    for framework in [&["vitest"][..], &[]] {
        let detailed = plan(framework, "subset.ts", &[]);
        for value in ["off", "2", "10%"] {
            assert_eq!(
                plan(framework, "subset.ts", &["--full-suite-threshold", value]),
                detailed
            );
        }
        let wide = plan(framework, "shared.ts", &["--full-suite-threshold", "off"]);
        assert_eq!(
            plan(framework, "shared.ts", &["--full-suite-threshold", "100%"]),
            wide
        );
        let result: Value = serde_json::from_slice(&wide).unwrap();
        assert_eq!(result["selected_tests"].as_array().unwrap().len(), 21);
        for value in ["1", "9%"] {
            let bytes = plan(framework, "subset.ts", &["--full-suite-threshold", value]);
            let result: Value = serde_json::from_slice(&bytes).unwrap();
            assert_eq!(result["fallback_triggered"], true);
            let reason = result["fallback_reason"].as_str().unwrap();
            assert!(
                reason.contains("2 of 21") && reason.contains(value),
                "{reason}"
            );
        }
    }
}

#[test]
fn threshold_counts_files_after_limits_and_filters() {
    for framework in [&["vitest"][..], &[]] {
        for (glob, selection) in [
            ("case-01.test.ts", "1 of 1 test"),
            ("case-0[12].test.ts", "2 of 2 tests"),
        ] {
            let args = ["--include-glob", glob];
            let bytes = plan(framework, "shared.ts", &args);
            let result: Value = serde_json::from_slice(&bytes).unwrap();
            assert_eq!(result["fallback_triggered"], true);
            assert_eq!(result["selected_tests"], serde_json::json!([]));
            assert_eq!(
                result["fallback_reason"],
                format!(
                    "Run the full suite. Selected {selection}, exceeding the threshold of 50%."
                )
            );
        }
        let args = ["--include-glob", "case-0[12].test.ts"];
        let half = plan(framework, "case-01.test.ts", &args);
        let result: Value = serde_json::from_slice(&half).unwrap();
        assert_eq!(result["selected_tests"].as_array().unwrap().len(), 1);
        let mut detailed = args.to_vec();
        detailed.extend(["--full-suite-threshold", "off"]);
        assert_eq!(half, plan(framework, "case-01.test.ts", &detailed));
    }
    let limited = |value| {
        plan(
            &["vitest"],
            "shared.ts",
            &["--limit-files", "2", "--full-suite-threshold", value],
        )
    };
    assert_eq!(limited("2"), limited("off"));
}

#[test]
fn threshold_wide_plan_has_no_individual_evidence() {
    let bytes = plan(&["vitest"], "shared.ts", &["--include-comment"]);
    let result: Value = serde_json::from_slice(&bytes).unwrap();
    insta::assert_snapshot!(
        "wide_test_plan",
        serde_json::to_string_pretty(&result).unwrap()
    );
    for format in ["paths", "commands"] {
        let out = invoke(&["vitest"], "shared.ts", &["--format", format]);
        assert!(!out.status.success());
        assert!(String::from_utf8_lossy(&out.stderr).contains("Run the full suite"));
    }
    for value in ["-1", "101%", "half", "0.5"] {
        assert!(
            !invoke(&["vitest"], "shared.ts", &["--full-suite-threshold", value])
                .status
                .success()
        );
    }
}

#[test]
fn threshold_counts_transitive_and_direct_owners() {
    let root = crate::common::fixture("vitest-barrel-initialization");
    let out = run(&[
        "tests",
        "plan",
        "vitest",
        "--root",
        root.to_str().unwrap(),
        "--changed-file",
        "src/label.ts",
    ]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let transitive: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert!(transitive["fallback_reason"]
        .as_str()
        .unwrap()
        .contains("Selected 30 of 44"));

    let bytes = plan(&["vitest"], "shared.ts", &["--direct-test-owner"]);
    let direct: Value = serde_json::from_slice(&bytes).unwrap();
    assert!(direct["fallback_reason"]
        .as_str()
        .unwrap()
        .contains("Selected 21 of 21"));
}

#[test]
fn threshold_uses_cargo_inline_tests_in_the_suite_size() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/test-plan/cargo-mounted-children");
    let out = run(&[
        "tests",
        "plan",
        "cargo",
        "--root",
        root.to_str().unwrap(),
        "--changed-file",
        "kite/src/lib.rs",
        "--full-suite-threshold",
        "0",
    ]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let result: Value = serde_json::from_slice(&out.stdout).unwrap();
    let reason = result["fallback_reason"].as_str().unwrap();
    assert!(reason.contains("of 4 tests"), "{reason}");
}

#[test]
fn compact_plan_readers_explain_omitted_test_details() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../test-cases/tests-audit");
    let document = root.join("compact.json");
    let envelope = root.join("compact-plan.json");
    let observations = root.join("changed-test-observations.json");
    let plan = document.to_str().unwrap();
    for (args, formats) in [
        (
            vec!["why", "tests/executed.test.mts", "--plan", plan],
            ["text", "json"],
        ),
        (vec!["graph", plan], ["mermaid", "json"]),
        (
            vec![
                "audit",
                "--plan",
                envelope.to_str().unwrap(),
                "--observations",
                observations.to_str().unwrap(),
            ],
            ["text", "json"],
        ),
    ] {
        for format in formats {
            let mut command = vec!["tests"];
            command.extend_from_slice(&args);
            command.extend(["--format", format]);
            let output = run(&command);
            let error = String::from_utf8_lossy(&output.stderr);
            assert!(!output.status.success(), "{command:?}");
            assert!(output.stdout.is_empty(), "{command:?}");
            assert!(
                error.contains("Run the full suite. Selected 5 of 5"),
                "{error}"
            );
            assert!(error.contains("--full-suite-threshold off"), "{error}");
        }
    }
}

#[test]
fn compact_plans_keep_edge_and_resource_warnings_from_later_changes() {
    let cases = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../test-cases/test-plan");
    for (fixture, mode, warnings) in [
        ("wide-static", &["vitest"][..], 0),
        ("wide-late-edge", &["vitest"], 1),
        ("wide-diagnostics", &[], 3),
        ("wide-diagnostics", &["vitest", "--config", "direct.yml"], 3),
        (
            "wide-diagnostics",
            &["vitest", "--config", "dependencies.yml"],
            3,
        ),
    ] {
        let root = cases.join(fixture);
        let report = |threshold: &str| {
            let mut args = vec!["tests", "plan"];
            args.extend_from_slice(mode);
            args.extend([
                "--root",
                root.to_str().unwrap(),
                "--changed-file",
                "a.ts",
                "--changed-file",
                "b.ts",
                "--full-suite-threshold",
                threshold,
            ]);
            let result = run(&args);
            assert!(result.status.success(), "{result:?}");
            serde_json::from_slice::<Value>(&result.stdout).unwrap()
        };
        let detailed = report("off");
        let compact = report("0");
        assert_eq!(compact["selected_tests"], serde_json::json!([]));
        assert_eq!(compact["fallback_triggered"], true);
        assert_eq!(detailed["warnings"].as_array().unwrap().len(), warnings);
        assert_eq!(compact["warnings"], detailed["warnings"], "{mode:?}");
    }
}

#[test]
fn threshold_help_describes_a_recommendation() {
    let output = run(&["tests", "plan", "--help"]);
    assert!(output.status.success());
    assert!(String::from_utf8(output.stdout)
        .unwrap()
        .contains("Recommend the full suite"));
}

#[test]
fn compact_renderers_keep_all_warnings_and_incomplete_coverage() {
    let cases = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../test-cases/test-plan");
    let root = cases.join("wide-diagnostics");
    let saved = cases.join("wide-diagnostics-plan.json");
    let render = |extra: &[&str]| {
        let mut args = vec![
            "tests",
            "plan",
            "vitest",
            "--root",
            root.to_str().unwrap(),
            "--changed-file",
            "a.ts",
            "--changed-file",
            "b.ts",
            "--changed-file",
            "package.json",
            "--full-suite-threshold",
            "0",
        ];
        args.extend_from_slice(extra);
        let out = run(&args);
        assert!(out.status.success(), "{out:?}");
        String::from_utf8(out.stdout).unwrap()
    };
    let json: Value = serde_json::from_str(&render(&["--include-comment"])).unwrap();
    let markdown = json["comment"].as_str().unwrap();
    let comment = run(&["tests", "comment", saved.to_str().unwrap()]);
    assert!(comment.status.success(), "{comment:?}");
    assert_eq!(
        String::from_utf8(comment.stdout).unwrap().trim_end(),
        markdown.trim_end()
    );
    for format in ["md", "markdown"] {
        assert_eq!(
            render(&["--format", format]).trim_end(),
            markdown.trim_end()
        );
    }
    let explain = render(&["--format", "explain"]);
    let warnings = json["warnings"].as_array().unwrap();
    assert_eq!(warnings.len(), 4);
    for text in [markdown, &explain] {
        assert!(
            text.contains("Run the full suite. Selected 2 of 2"),
            "{text}"
        );
        assert!(text.contains("Incomplete dependency coverage"), "{text}");
        assert!(text.contains("dependency-baseline-missing"), "{text}");
        assert!(text.contains("--base"), "{text}");
        for warning in warnings {
            assert!(
                text.contains(warning["message"].as_str().unwrap()),
                "{text}"
            );
        }
        assert!(!text.contains("No tests selected"), "{text}");
        assert!(!text.contains("Selected Tests"), "{text}");
        assert!(!text.contains("0 selected test(s)"), "{text}");
    }
}

#[test]
fn report_size_counts_the_requested_format_in_utf16() {
    assert_eq!(
        no_mistakes::tests::plan::size::ReportSizeLimit::default().0,
        536_870_888
    );
    let root =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../test-cases/test-plan/report-size");
    for format in ["json", "paths", "commands", "explain", "markdown", "md"] {
        let render = |limit: &str| {
            run(&[
                "tests",
                "plan",
                "vitest",
                "--root",
                root.to_str().unwrap(),
                "--changed-file",
                "shared.ts",
                "--format",
                format,
                "--full-suite-threshold",
                "1",
                "--report-size-limit",
                limit,
            ])
        };
        let full = render("off");
        assert!(full.status.success(), "{full:?}");
        let text = std::str::from_utf8(&full.stdout).unwrap();
        assert!(text.contains("🧪.test.ts"), "{text}");
        let length = text.encode_utf16().count();
        for limit in [length, length + 1] {
            assert_eq!(render(&limit.to_string()).stdout, full.stdout);
        }
        let small = render(&(length - 1).to_string());
        let message = format!(
            "at least {length} characters, exceeding the report size limit of {}",
            length - 1
        );
        if matches!(format, "paths" | "commands") {
            assert!(!small.status.success());
            assert!(small.stdout.is_empty());
            assert!(
                String::from_utf8_lossy(&small.stderr).contains(&message),
                "{small:?}"
            );
        } else {
            assert!(small.status.success(), "{small:?}");
            let text = String::from_utf8(small.stdout).unwrap();
            assert!(
                text.contains(&message) && !text.contains("🧪.test.ts"),
                "{text}"
            );
        }
    }
}

#[test]
fn report_size_preserves_prior_threshold_and_compacts_comments() {
    let detailed = plan(&["vitest"], "subset.ts", &["--include-comment"]);
    let detailed_units = std::str::from_utf8(&detailed)
        .unwrap()
        .encode_utf16()
        .count();
    assert_eq!(
        plan(
            &["vitest"],
            "subset.ts",
            &[
                "--include-comment",
                "--report-size-limit",
                &detailed_units.to_string(),
            ],
        ),
        detailed
    );
    let commands = plan(
        &["vitest"],
        "subset.ts",
        &["--format", "commands", "--report-size-limit", "off"],
    );
    let command_units = std::str::from_utf8(&commands)
        .unwrap()
        .encode_utf16()
        .count();
    assert_eq!(
        plan(
            &["vitest"],
            "subset.ts",
            &[
                "--format",
                "commands",
                "--report-size-limit",
                &command_units.to_string(),
            ],
        ),
        commands
    );
    let partial = invoke(
        &["vitest"],
        "subset.ts",
        &[
            "--format",
            "commands",
            "--report-size-limit",
            &(command_units - 1).to_string(),
        ],
    );
    assert!(!partial.status.success());
    assert!(partial.stdout.is_empty());
    let wide = plan(&["vitest"], "shared.ts", &["--report-size-limit", "1"]);
    assert_eq!(wide, plan(&["vitest"], "shared.ts", &[]));
    let compact = plan(
        &["vitest"],
        "subset.ts",
        &["--report-size-limit", "100", "--include-comment"],
    );
    let report: Value = serde_json::from_slice(&compact).unwrap();
    assert_eq!(report["fallback_triggered"], true);
    assert_eq!(report["selected_tests"], serde_json::json!([]));
    assert!(report.get("execution_targets").is_none() && report.get("groups").is_none());
    assert!(report["comment"]
        .as_str()
        .unwrap()
        .contains("at least 101 characters"));
    let invalid = invoke(&["vitest"], "subset.ts", &["--report-size-limit", "10%"]);
    assert!(!invalid.status.success());
    assert!(String::from_utf8_lossy(&invalid.stderr).contains("--report-size-limit"));
}

#[test]
fn compact_preserves_unresolved_runner_warnings() {
    for (framework, fixture, changed, kind) in [
        (
            "kotlin",
            "fixtures/napi/kotlin-orchard",
            "shed/src/commonTest/kotlin/PearTest.kt",
            "kotlin-task-unresolved",
        ),
        (
            "cargo",
            "fixtures/test-plan/cargo-target-ownership",
            "crates/engine/src/tests.rs",
            "cargo-target-unresolved",
        ),
    ] {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join(fixture);
        let render = |threshold: &str, size: &str| {
            let output = run(&[
                "tests",
                "plan",
                framework,
                "--root",
                root.to_str().unwrap(),
                "--changed-file",
                changed,
                "--full-suite-threshold",
                threshold,
                "--report-size-limit",
                size,
                "--include-comment",
            ]);
            assert!(output.status.success(), "{output:?}");
            serde_json::from_slice::<Value>(&output.stdout).unwrap()
        };
        let full = render("off", "off");
        assert!(
            full["warnings"]
                .as_array()
                .unwrap()
                .iter()
                .any(|w| w["type"] == kind && w["file"] == changed),
            "{full}"
        );
        for compact in [render("0", "off"), render("off", "1")] {
            assert_eq!(compact["warnings"], full["warnings"]);
            assert_eq!(compact["selected_tests"], serde_json::json!([]));
            assert!(compact.get("execution_targets").is_none());
            assert!(compact["comment"].as_str().unwrap().contains(kind));
        }
    }
}
