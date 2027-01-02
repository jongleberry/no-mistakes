// no-mistakes-disable-file test-correspondence: CLI subprocess test exercises the compiled no-mistakes binary

use crate::gitignore_fixture;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::process::Command;

fn bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_no-mistakes"))
}

fn fixture() -> tempfile::TempDir {
    gitignore_fixture::materialize_saved("../test-plan/computed-read-triggers")
}

fn run(root: &Path, args: &[&str]) -> std::process::Output {
    Command::new(bin())
        .args(args)
        .arg("--root")
        .arg(root)
        .args(["--jobs", "1"])
        .output()
        .expect("no-mistakes should run")
}

fn plan_json(root: &Path, args: &[&str]) -> Value {
    let mut full = vec!["tests", "plan", "vitest", "--full-suite-threshold=off"];
    full.extend_from_slice(args);
    full.push("--json");
    let output = run(root, &full);
    assert!(
        output.status.success(),
        "{args:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).unwrap()
}

fn selected(plan: &Value) -> Vec<&str> {
    plan["selected_tests"]
        .as_array()
        .unwrap()
        .iter()
        .map(|test| test["test_file"].as_str().unwrap())
        .collect()
}

fn warning_locs(plan: &Value) -> Vec<(&str, &str, Option<u64>)> {
    plan["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|w| {
            (
                w["type"].as_str().unwrap(),
                w["file"].as_str().unwrap(),
                w["line"].as_u64(),
            )
        })
        .collect()
}

#[test]
fn reached_dynamic_reads_warn_through_diamond_and_parallel_paths_without_fallback() {
    let fixture = fixture();
    let plan = plan_json(fixture.path(), &["--changed-file", "src/shared.mts"]);
    assert_eq!(plan["fallback_triggered"], false, "{plan:#}");
    assert_eq!(
        selected(&plan),
        [
            "qa/diamond.test.mts",
            "qa/known-read.test.mts",
            "qa/parallel.test.mts"
        ],
        "{plan:#}"
    );
    assert_eq!(
        warning_locs(&plan),
        [("dynamic-resource-path", "qa/dynamic-helper.mts", Some(9))],
        "{plan:#}"
    );
    let msg = plan["warnings"][0]["message"].as_str().unwrap();
    assert!(msg.contains("static path"), "{msg}");
    assert!(msg.contains("testPlan.vitest.fullSuiteTriggers"), "{msg}");
    assert!(!msg.contains("known-read"), "{msg}");
    assert!(!msg.contains("unreached"), "{msg}");

    let diamond_only = plan_json(fixture.path(), &["--changed-file", "src/diamond-only.mts"]);
    assert_eq!(diamond_only["fallback_triggered"], false, "{diamond_only:#}");
    assert_eq!(selected(&diamond_only), ["qa/diamond-only.test.mts"]);
    assert_eq!(
        warning_locs(&diamond_only),
        [("dynamic-resource-path", "qa/z-diamond-helper.mts", Some(9))],
        "{diamond_only:#}"
    );
}

#[test]
fn unreached_dynamic_reads_do_not_warn_and_direct_owner_warns_on_selected_test() {
    let fixture = fixture();
    let unrelated = plan_json(fixture.path(), &["--changed-file", "src/unrelated.mts"]);
    assert_eq!(unrelated["fallback_triggered"], false);
    assert_eq!(selected(&unrelated), ["qa/unreached.test.mts"]);
    assert_eq!(
        warning_locs(&unrelated),
        [("dynamic-resource-path", "qa/unreached.test.mts", Some(11))]
    );

    let direct_owner = plan_json(
        fixture.path(),
        &["--changed-file", "src/direct-only.mts", "--direct-test-owner"],
    );
    assert_eq!(selected(&direct_owner), ["qa/direct-reader.test.mts"]);
    assert_eq!(
        warning_locs(&direct_owner),
        [(
            "dynamic-resource-path",
            "qa/direct-reader.test.mts",
            Some(11)
        )]
    );

    let known = plan_json(fixture.path(), &["--changed-file", "palette.txt"]);
    assert_eq!(selected(&known), ["qa/known-read.test.mts"]);
    assert_eq!(known["warnings"], json!([]));
}

#[test]
fn more_than_three_reached_dynamic_reads_group_into_one_warning() {
    let fixture = fixture();
    let plan = plan_json(fixture.path(), &["--changed-file", "src/many.mts"]);
    assert_eq!(plan["fallback_triggered"], false);
    assert_eq!(selected(&plan), ["qa/many-reads.test.mts"]);
    let warnings = plan["warnings"].as_array().unwrap();
    assert_eq!(warnings.len(), 1, "{warnings:#?}");
    assert_eq!(warnings[0]["type"], "dynamic-resource-path");
    assert_eq!(warnings[0]["file"], "qa/many-reads.test.mts");
    assert_eq!(warnings[0]["line"], 11);
    let msg = warnings[0]["message"].as_str().unwrap();
    assert!(msg.contains("5 reached call sites"), "{msg}");
    assert!(msg.contains("qa/many-reads.test.mts:11"), "{msg}");
    assert!(msg.contains("qa/many-reads.test.mts:12"), "{msg}");
    assert!(msg.contains("qa/many-reads.test.mts:13"), "{msg}");
    assert!(msg.contains("and 2 more"), "{msg}");
    assert!(msg.contains("testPlan.vitest.fullSuiteTriggers"), "{msg}");

    let explain = run(
        fixture.path(),
        &[
            "tests",
            "plan",
            "vitest",
            "--full-suite-threshold=off",
            "--changed-file",
            "src/many.mts",
            "--format",
            "explain",
        ],
    );
    assert!(explain.status.success());
    let text = String::from_utf8(explain.stdout).unwrap();
    for line in 11..=15 {
        assert!(
            text.contains(&format!("qa/many-reads.test.mts:{line}")),
            "{text}"
        );
    }
}

#[test]
fn named_trigger_tests_field_selects_explicit_readers_without_full_suite_fallback() {
    let fixture = fixture();
    let plan = plan_json(
        fixture.path(),
        &[
            "--config",
            "trigger-tests.no-mistakes.yml",
            "--changed-file",
            "palette.txt",
        ],
    );
    assert_eq!(plan["fallback_triggered"], false, "{plan:#}");
    assert_eq!(
        selected(&plan),
        [
            "qa/diamond.test.mts",
            "qa/direct-reader.test.mts",
            "qa/known-read.test.mts",
            "qa/parallel.test.mts",
        ],
        "{plan:#}"
    );
    let diamond = plan["selected_tests"]
        .as_array()
        .unwrap()
        .iter()
        .find(|test| test["test_file"] == "qa/diamond.test.mts")
        .unwrap();
    assert_eq!(diamond["reasons"][0]["via"], json!(["configured-trigger"]));
    assert_eq!(
        warning_locs(&plan),
        [(
            "dynamic-resource-path",
            "qa/direct-reader.test.mts",
            Some(11)
        )],
        "{plan:#}"
    );

    let negated = plan_json(
        fixture.path(),
        &[
            "--config",
            "trigger-tests-negated.no-mistakes.yml",
            "--changed-file",
            "palette.txt",
        ],
    );
    assert_eq!(
        selected(&negated),
        [
            "qa/diamond.test.mts",
            "qa/known-read.test.mts",
            "qa/parallel.test.mts",
        ]
    );
    assert_eq!(negated["fallback_triggered"], false);
    assert_eq!(negated["warnings"], json!([]));

    let skipped_on_test = plan_json(
        fixture.path(),
        &[
            "--config",
            "trigger-tests.no-mistakes.yml",
            "--changed-file",
            "qa/known-read.test.mts",
        ],
    );
    assert_eq!(selected(&skipped_on_test), ["qa/known-read.test.mts"]);

    let opted_in = plan_json(
        fixture.path(),
        &[
            "--config",
            "trigger-tests-changed.no-mistakes.yml",
            "--changed-file",
            "qa/known-read.test.mts",
        ],
    );
    assert_eq!(
        selected(&opted_in),
        ["qa/known-read.test.mts", "qa/parallel.test.mts"]
    );
    assert_eq!(opted_in["fallback_triggered"], false);
}

#[test]
fn config_resolve_includes_normalized_trigger_tests() {
    let fixture = fixture();
    let output = run(
        fixture.path(),
        &["config", "resolve", "--config", "trigger-tests.no-mistakes.yml"],
    );
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let resolved: Value = serde_json::from_slice(&output.stdout).unwrap();
    let trigger = &resolved["vitestFullSuiteTriggers"][0];
    assert_eq!(
        trigger["tests"],
        json!([
            "qa/diamond.test.mts",
            "qa/direct-reader.test.mts",
            "qa/parallel.test.mts"
        ])
    );
    assert_eq!(trigger["includeChangedTests"], false);
}

#[test]
fn no_mistakes_config_rule_reports_missing_trigger_test_path() {
    let fixture = fixture();
    let output = run(
        fixture.path(),
        &[
            "check",
            "--config",
            "missing-trigger-test.no-mistakes.yml",
            "--format",
            "json",
        ],
    );
    assert_eq!(
        output.status.code(),
        Some(1),
        "stdout: {}\nstderr: {}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let report: Value = serde_json::from_slice(&output.stdout).unwrap();
    let messages: Vec<&str> = report["rules"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|f| f["message"].as_str())
        .collect();
    assert!(
        messages.iter().any(|msg| {
            msg.contains("testPlan.vitest.fullSuiteTriggers.triggers[0].tests[0]")
                && msg.contains("qa/does-not-exist.test.mts")
        }),
        "{messages:#?}"
    );
}

#[test]
fn category_fallback_selects_mixed_targets_and_trigger_tests() {
    let fixture = gitignore_fixture::materialize_saved("../test-plan/changes-fallback-tests");
    let reports = [
        plan_json(fixture.path(), &["--changes", "reports/mixed-unmatched.json"]),
        serde_json::from_slice(
            &run(
                fixture.path(),
                &["tests", "plan", "--full-suite-threshold=off", "--changes", "reports/mixed-unmatched.json", "--json"],
            )
            .stdout,
        )
        .unwrap(),
    ];
    for report in reports {
        assert_eq!(selected(&report), ["tests/extra.test.ts", "tests/unit.test.ts"], "{report}");
        assert_eq!(report["fallback_triggered"], true);
        let msg = report["warnings"][0]["message"].as_str().unwrap_or("");
        assert!(msg.contains("configured runner targets and trigger tests"), "{msg}");
    }
}

#[test]
fn category_fallback_selects_tests_only_trigger_without_full_suite() {
    let fixture = gitignore_fixture::materialize_saved("../test-plan/changes-fallback-tests");
    let reports = [
        plan_json(fixture.path(), &["--changes", "reports/tests-only-unmatched.json"]),
        serde_json::from_slice(
            &run(
                fixture.path(),
                &["tests", "plan", "--full-suite-threshold=off", "--changes", "reports/tests-only-unmatched.json", "--json"],
            )
            .stdout,
        )
        .unwrap(),
    ];
    for report in reports {
        assert_eq!(selected(&report), ["tests/extra.test.ts"], "{report}");
        assert_eq!(report["fallback_triggered"], true);
        let msg = report["warnings"][0]["message"].as_str().unwrap_or("");
        assert!(msg.contains("configured trigger tests"), "{msg}");
    }
}

#[test]
fn unmatched_trigger_tests_errors_for_its_runner_and_not_other_runners() {
    let fixture = gitignore_fixture::materialize_saved("../test-plan/trigger-tests-runners");
    let missing = run(
        fixture.path(),
        &[
            "tests",
            "plan",
            "vitest",
            "--full-suite-threshold=off",
            "--changed-file",
            "palette.txt",
            "--json",
        ],
    );
    assert!(!missing.status.success(), "expected unmatched tests error");
    let stderr = String::from_utf8_lossy(&missing.stderr);
    assert!(
        stderr.contains(".no-mistakes.yml")
            && stderr.contains("testPlan.vitest.fullSuiteTriggers.triggers[0].tests[0]")
            && stderr.contains("tests/does-not-exist.test.ts"),
        "{stderr}"
    );
    let negated = run(
        fixture.path(),
        &[
            "tests",
            "plan",
            "vitest",
            "--config",
            "negated-empty.no-mistakes.yml",
            "--full-suite-threshold=off",
            "--changed-file",
            "palette.txt",
            "--json",
        ],
    );
    assert!(!negated.status.success(), "expected all-negated tests error");
    let negated_stderr = String::from_utf8_lossy(&negated.stderr);
    assert!(
        negated_stderr.contains("negated-empty.no-mistakes.yml")
            && negated_stderr.contains("testPlan.vitest.fullSuiteTriggers.triggers[0].tests")
            && negated_stderr.contains("tests/unit.test.ts"),
        "{negated_stderr}"
    );
    let other_runner = run(
        fixture.path(),
        &[
            "tests",
            "plan",
            "playwright",
            "--full-suite-threshold=off",
            "--changed-file",
            "palette.txt",
            "--json",
        ],
    );
    assert!(
        other_runner.status.success(),
        "vitest error leaked to playwright: {}",
        String::from_utf8_lossy(&other_runner.stderr)
    );
}

#[test]
fn category_fallback_with_include_glob_excluding_trigger_tests_does_not_widen() {
    let fixture = gitignore_fixture::materialize_saved("../test-plan/changes-fallback-tests");
    let cases: &[(&str, &str, &[&str], &str)] = &[
        (
            "reports/tests-only-unmatched.json",
            "tests/other.test.ts",
            &[],
            "Selected configured trigger tests.",
        ),
        (
            "reports/mixed-unmatched.json",
            "tests/{unit,other}.test.ts",
            &["tests/unit.test.ts"],
            "Selected configured runner targets and trigger tests.",
        ),
    ];
    for &(changes, include_glob, expected, expected_msg) in cases {
        let args = [
            "tests", "plan", "vitest", "--full-suite-threshold=off",
            "--changes", changes, "--include-glob", include_glob, "--json",
        ];
        let output = run(fixture.path(), &args);
        assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
        let report: Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(selected(&report), expected, "{changes}: {report}");
        assert_eq!(report["fallback_triggered"], true);
        let msg = report["warnings"][0]["message"].as_str().unwrap_or("");
        assert!(msg.contains(expected_msg), "{changes}: {msg}");
    }
}

#[test]
fn reached_bad_glob_helper_emits_unsupported_resource_pattern() {
    let fixture = gitignore_fixture::materialize_saved("../test-plan/reached-bad-glob");
    let report = plan_json(fixture.path(), &["--changed-file", "src/entry.mts"]);
    assert_eq!(selected(&report), ["qa/diamond.test.mts"]);
    let warnings = report["warnings"].as_array().unwrap();
    assert_eq!(warnings.len(), 1, "{warnings:#?}");
    assert_eq!(warnings[0]["type"], "unsupported-resource-pattern");
    assert_eq!(warnings[0]["file"], "qa/z-bad-glob-helper.mts");
    assert_eq!(warnings[0]["line"], 6);
}

#[test]
fn local_reader_arguments_select_tests_and_report_unresolved_reads() {
    let fixture = gitignore_fixture::materialize_saved("../test-plan/root-reader");
    let plan = |input| plan_json(fixture.path(), &["--changed-file", input]);

    for input in [
        "assets/published.tf",
        "assets/second.tf",
        "assets/constant.tf",
    ] {
        let result = plan(input);
        assert_eq!(selected(&result), ["variations.test.ts"], "{result:#}");
        // Other callers of the export, forwarding and reassignment remain unknown.
        assert_eq!(
            warning_locs(&result),
            [4, 6, 12].map(|line| ("dynamic-resource-path", "variations.test.ts", Some(line)))
        );
    }

    for input in ["assets/forwarded.tf", "assets/ignored.tf"] {
        let result = plan(input);
        assert!(selected(&result).is_empty(), "{result:#}");
        assert_eq!(result["unaccounted_changed_files"], json!([input]));
    }
}
