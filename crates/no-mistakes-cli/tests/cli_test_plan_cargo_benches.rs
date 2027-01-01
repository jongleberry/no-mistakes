// no-mistakes-disable-file test-correspondence: CLI subprocess test exercises the compiled no-mistakes binary
use crate::common::{run, stdout};
use serde_json::Value;
use std::path::{Path, PathBuf};

fn bench_fixture(name: &str) -> PathBuf {
    no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/test-plan/cargo-bench-plan")
            .join(name),
    )
}

fn plan_cargo(root: &Path, args: &[&str]) -> Value {
    let mut full = vec![
        "tests",
        "plan",
        "cargo",
        "--full-suite-threshold=off",
        "--root",
        root.to_str().unwrap(),
    ];
    full.extend_from_slice(args);
    full.extend(["--format", "json"]);
    let output = run(&full);
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_str(&stdout(&output)).unwrap()
}

fn impacted(root: &Path, args: &[&str]) -> Value {
    let mut full = vec!["impacted-checks", "--root", root.to_str().unwrap()];
    full.extend_from_slice(args);
    full.extend(["--format", "json"]);
    let output = run(&full);
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_str(&stdout(&output)).unwrap()
}

fn has_bench_skipped(report: &Value, file: &str) -> bool {
    report["warnings"].as_array().is_some_and(|warnings| {
        warnings
            .iter()
            .any(|w| w["type"] == "cargo-bench-skipped" && w["file"] == file)
    })
}

fn selected_files(plan: &Value) -> Vec<&str> {
    plan["selected_tests"]
        .as_array()
        .unwrap()
        .iter()
        .map(|test| test["test_file"].as_str().unwrap())
        .collect()
}

#[test]
fn bench_only_files_skip_fallback_and_explain_why() {
    let root = bench_fixture("bench-only");
    for file in [
        "app/benches/auto.rs",
        "app/benches/auto_helper/mod.rs",
        "app/benches/auto/part.rs",
        "app/benches/nested/main.rs",
        "app/benches/nested/sub.rs",
        "app/custom/perf.rs",
        "app/custom/util.rs",
        "cli/benches/check_timeout.rs",
    ] {
        let plan = plan_cargo(&root, &["--changed-file", file]);
        assert_eq!(plan["fallback_triggered"], false, "{file}: {plan:#}");
        assert!(selected_files(&plan).is_empty(), "{file}: {plan:#}");
        assert_eq!(
            plan["changed_files"],
            serde_json::json!([file]),
            "{file}: {plan:#}"
        );
        assert!(has_bench_skipped(&plan, file), "{file}: {plan:#}");

        let report = impacted(&root, &["--changed-file", file]);
        assert_eq!(report["fallback_triggered"], false, "{file}: {report:#}");
        assert_eq!(
            report["checks"],
            serde_json::json!([]),
            "{file}: {report:#}"
        );
        assert_eq!(
            report["changed_files"],
            serde_json::json!([file]),
            "{file}: {report:#}"
        );
        assert!(has_bench_skipped(&report, file), "{file}: {report:#}");
    }

    let explain = run(&[
        "tests",
        "plan",
        "cargo",
        "--full-suite-threshold=off",
        "--root",
        root.to_str().unwrap(),
        "--changed-file",
        "app/benches/auto.rs",
        "--format",
        "explain",
    ]);
    assert!(explain.status.success(), "{explain:?}");
    let text = stdout(&explain);
    assert!(text.contains("app/benches/auto.rs"), "{text}");
    assert!(text.contains("cargo-bench-skipped"), "{text}");

    let cmds = run(&[
        "tests",
        "plan",
        "cargo",
        "--full-suite-threshold=off",
        "--root",
        root.to_str().unwrap(),
        "--changed-file",
        "app/benches/auto.rs",
        "--format",
        "commands",
    ]);
    assert!(cmds.status.success(), "{cmds:?}");
    let stderr = String::from_utf8_lossy(&cmds.stderr);
    assert!(stderr.contains("app/benches/auto.rs"), "{stderr}");
    assert!(stderr.contains("benchmark target"), "{stderr}");
}

#[test]
fn unchanged_opaque_benches_do_not_widen_and_autobenches_false_keeps_fallback() {
    let root = bench_fixture("bench-only");
    let lib_plan = plan_cargo(&root, &["--changed-file", "app/src/lib.rs"]);
    assert_eq!(lib_plan["fallback_triggered"], false, "{lib_plan:#}");
    assert_eq!(selected_files(&lib_plan), vec!["app/tests/smoke.rs"]);
    assert!(!lib_plan["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .any(|w| w["type"] == "cargo-bench-skipped"));

    let lib_impact = impacted(&root, &["--changed-file", "app/src/lib.rs"]);
    assert_eq!(lib_impact["fallback_triggered"], false, "{lib_impact:#}");

    let orphan = plan_cargo(&root, &["--changed-file", "manual/benches/orphan.rs"]);
    assert_eq!(orphan["fallback_triggered"], true, "{orphan:#}");
    assert!(
        !has_bench_skipped(&orphan, "manual/benches/orphan.rs"),
        "{orphan:#}"
    );
}

#[test]
fn all_targets_configs_and_unaccounted_fallback_keep_their_contracts() {
    let root = bench_fixture("bench-only");
    let clippy = impacted(
        &root,
        &[
            "--config",
            "all-targets.yml",
            "--changed-file",
            "app/custom/perf.rs",
        ],
    );
    assert_eq!(clippy["fallback_triggered"], false, "{clippy:#}");
    assert!(
        has_bench_skipped(&clippy, "app/custom/perf.rs"),
        "{clippy:#}"
    );
    assert!(
        clippy["checks"].as_array().unwrap().iter().any(|check| {
            check["kind"] == "generic"
                && check["name"] == "cargo-clippy-all-targets"
                && check["files"] == serde_json::json!(["app/custom/perf.rs"])
        }),
        "{clippy:#}"
    );

    let all_env = plan_cargo(
        &root,
        &[
            "--config",
            "all-targets.yml",
            "--environment",
            "all",
            "--changed-file",
            "app/custom/perf.rs",
        ],
    );
    assert_eq!(all_env["fallback_triggered"], true, "{all_env:#}");
    assert!(
        !has_bench_skipped(&all_env, "app/custom/perf.rs"),
        "{all_env:#}"
    );

    let trigger = plan_cargo(
        &root,
        &[
            "--config",
            "all-targets.yml",
            "--changed-file",
            "app/benches/auto.rs",
        ],
    );
    assert_eq!(trigger["fallback_triggered"], true, "{trigger:#}");
    assert!(
        !has_bench_skipped(&trigger, "app/benches/auto.rs"),
        "{trigger:#}"
    );

    let ci_env = plan_cargo(
        &root,
        &[
            "--config",
            "all-targets.yml",
            "--environment",
            "ci",
            "--changed-file",
            "app/custom/perf.rs",
        ],
    );
    assert_eq!(ci_env["fallback_triggered"], false, "{ci_env:#}");
    assert!(selected_files(&ci_env).is_empty(), "{ci_env:#}");
    assert!(
        has_bench_skipped(&ci_env, "app/custom/perf.rs"),
        "{ci_env:#}"
    );
}

#[test]
fn shared_modules_keep_existing_selection_and_bench_only_sibling_skips() {
    let root = bench_fixture("bench-shared");
    for (file, expected_test) in [
        ("app/src/shared_mod.rs", "app/tests/it.rs"),
        ("app/benches/path_shared.rs", "app/tests/it.rs"),
        ("app/benches/bin_inc.rs", "app/tests/it.rs"),
        ("app/benches/cross_shared.rs", "other/tests/cross.rs"),
    ] {
        let plan = plan_cargo(&root, &["--changed-file", file]);
        assert!(
            selected_files(&plan).contains(&expected_test),
            "{file}: {plan:#}"
        );
        assert!(!has_bench_skipped(&plan, file), "{file}: {plan:#}");

        let report = impacted(&root, &["--changed-file", file]);
        assert!(!has_bench_skipped(&report, file), "{file}: {report:#}");
        assert!(
            !report["checks"].as_array().unwrap().is_empty(),
            "{file}: {report:#}"
        );
    }

    let only = plan_cargo(&root, &["--changed-file", "app/benches/only_bench.rs"]);
    assert_eq!(only["fallback_triggered"], false, "{only:#}");
    assert!(selected_files(&only).is_empty(), "{only:#}");
    assert!(
        has_bench_skipped(&only, "app/benches/only_bench.rs"),
        "{only:#}"
    );
}

#[test]
fn bench_targets_with_test_true_keep_existing_behavior() {
    let root = bench_fixture("bench-test-true");
    for (file, name) in [("benches/fast.rs", "fast"), ("custom/perf.rs", "custom")] {
        let plan = plan_cargo(&root, &["--changed-file", file]);
        assert_eq!(plan["fallback_triggered"], true, "{file}: {plan:#}");
        assert!(selected_files(&plan).contains(&file), "{file}: {plan:#}");
        assert!(!has_bench_skipped(&plan, file), "{file}: {plan:#}");
        assert!(
            plan["execution_targets"]
                .as_array()
                .unwrap()
                .iter()
                .any(|t| t["runner_args"][4] == "--bench" && t["runner_args"][5] == name),
            "{file}: {plan:#}"
        );

        let report = impacted(&root, &["--changed-file", file]);
        assert!(!has_bench_skipped(&report, file), "{file}: {report:#}");
        assert!(
            !report["checks"].as_array().unwrap().is_empty(),
            "{file}: {report:#}"
        );
    }

    let gated = plan_cargo(&root, &["--changed-file", "benches/gated.rs"]);
    assert_eq!(gated["fallback_triggered"], true, "{gated:#}");
    assert_eq!(
        gated["fallback_reason"], "`benches/gated.rs` did not trace to any specific Cargo test",
        "{gated:#}"
    );
    assert!(!has_bench_skipped(&gated, "benches/gated.rs"), "{gated:#}");

    let lib = plan_cargo(&root, &["--changed-file", "src/lib.rs"]);
    assert_eq!(lib["fallback_triggered"], true, "{lib:#}");
    assert!(!lib["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .any(|w| w["type"] == "cargo-bench-skipped"));
}

#[test]
fn unreadable_manifest_keeps_full_suite_fallback_for_benches() {
    let root = bench_fixture("bench-bad-manifest");
    for file in ["broken/benches/perf.rs", "app/benches/app_bench.rs"] {
        let plan = plan_cargo(&root, &["--changed-file", file]);
        assert_eq!(plan["fallback_triggered"], true, "{file}: {plan:#}");
        assert_eq!(
            plan["fallback_reason"], "Cargo manifest could not be parsed",
            "{file}: {plan:#}"
        );
        assert_eq!(
            selected_files(&plan),
            vec!["app/tests/smoke.rs"],
            "{file}: {plan:#}"
        );
        assert!(!has_bench_skipped(&plan, file), "{file}: {plan:#}");

        let report = impacted(&root, &["--changed-file", file]);
        assert_eq!(report["fallback_triggered"], true, "{file}: {report:#}");
        assert!(!has_bench_skipped(&report, file), "{file}: {report:#}");
    }
}
