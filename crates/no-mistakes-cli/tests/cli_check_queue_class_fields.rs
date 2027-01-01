//! Queues that a class holds in a field, next to module-level controls.
use std::{path::PathBuf, process::Command};

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/queue-ast-hop")
        .join(name)
        .join("fixture")
}

#[test]
fn queue_class_fields_check_json_snapshot() {
    let result = crate::check_json_snapshot::assert_saved_fixture_report(
        "queue_class_fields",
        &[("forms", fixture("class-fields"), PathBuf::new())],
        &[],
        &[],
    );
    assert!(result["forms"]["report"]["queues"]
        .as_array()
        .unwrap()
        .iter()
        .any(|row| row["job"] == "static-job" && row["kind"] == "unbounded-job-retention"));
}

#[test]
fn queue_class_fields_clean_twin_has_no_findings() {
    let mut prepare = |_: &mut serde_json::Value| {};
    crate::check_json_snapshot::assert_saved_fixture_checked(
        "queue_class_fields_clean",
        &[("clean", fixture("class-fields-clean"), PathBuf::new())],
        &[],
        true,
        &[],
        &mut prepare,
    );
}

#[test]
fn queue_class_fields_queues_check_diagnostics_snapshot() {
    let report = queues_check("class-fields");
    let parsed: serde_json::Value = serde_json::from_str(&report).unwrap();
    assert!(
        !parsed["diagnostics"]
            .as_array()
            .unwrap()
            .iter()
            .any(|note| { note["file"] == "src/unread-workers.ts" && note["line"] == 15 }),
        "StaticHolder.queue supplies the worker's job"
    );
    insta::assert_snapshot!(report);
}

/// `queues check --include-diagnostics`, which also shows what was not judged.
fn queues_check(name: &str) -> String {
    queues(name, &["check", "--include-diagnostics"])
}

fn queues(name: &str, command: &[&str]) -> String {
    let root = fixture(name);
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args([
            "--lock-timeout",
            "0",
            "--jobs",
            "1",
            "queues",
            "--root",
            root.to_str().unwrap(),
            "--format",
            "json",
        ])
        .args(command)
        .output()
        .unwrap();
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    serde_json::to_string_pretty(&report).unwrap()
}

#[test]
fn queue_class_workers_clean_twin_has_no_findings() {
    let reports = crate::check_json_snapshot::assert_saved_fixture_report(
        "queue_class_workers_clean",
        &[
            (
                "declarations",
                fixture("class-workers-clean"),
                PathBuf::new(),
            ),
            ("unnamed", fixture("class-workers-unnamed"), PathBuf::new()),
        ],
        &[],
        &[],
    );
    for name in ["declarations", "unnamed"] {
        assert_eq!(reports[name]["exitCode"], 0);
        assert_eq!(reports[name]["report"]["queues"], serde_json::json!([]));
    }
    let warnings = &reports["declarations"]["report"]["warnings"];
    assert!(warnings[0]
        .as_str()
        .unwrap()
        .contains("unmatched-producer was not judged"));
}

#[test]
fn queue_class_workers_unnamed_diagnostics_snapshot() {
    insta::assert_snapshot!(queues_check("class-workers-unnamed"));
}

#[test]
fn queue_class_workers_clean_diagnostics_snapshot() {
    insta::assert_snapshot!(queues_check("class-workers-clean"));
}

#[test]
fn queue_class_workers_reported_snapshot() {
    insta::assert_snapshot!(queues_check("class-workers"));
}

#[test]
fn queue_class_field_imports_snapshot() {
    insta::assert_snapshot!(queues_check("class-field-imports"));
}

#[test]
fn namespace_worker_factory_clean_twin_has_no_findings() {
    let mut prepare = |_: &mut serde_json::Value| {};
    crate::check_json_snapshot::assert_saved_fixture_checked(
        "queue_namespace_worker_factory_clean",
        &[("clean", fixture("namespace-worker-factory"), PathBuf::new())],
        &[],
        true,
        &[],
        &mut prepare,
    );
}

#[test]
fn namespace_worker_factory_unmatched_snapshot() {
    insta::assert_snapshot!(queues_check("namespace-worker-factory-unmatched"));
}

/// `queues.parcels.add()` on a namespace import, as `parcels.add()` on a named one.
#[test]
fn queue_namespace_enqueue_check_json_snapshot() {
    crate::check_json_snapshot::assert_saved_fixture_report(
        "queue_namespace_enqueue",
        &[("forms", fixture("namespace-enqueue"), PathBuf::new())],
        &[],
        &[],
    );
}

#[test]
fn queue_namespace_enqueue_edges_snapshot() {
    insta::assert_snapshot!(queues("namespace-enqueue", &["edges"]));
}

/// A named namespace export resolves to the queue whose job options are checked.
#[test]
fn queue_namespace_enqueue_diagnostics_snapshot() {
    insta::assert_snapshot!(queues_check("namespace-enqueue"));
}

/// A member that is no queue, and a parameter that hides the import, stay quiet.
#[test]
fn queue_namespace_enqueue_clean_twin_has_no_findings() {
    let mut prepare = |_: &mut serde_json::Value| {};
    crate::check_json_snapshot::assert_saved_fixture_checked(
        "queue_namespace_enqueue_clean",
        &[("clean", fixture("namespace-enqueue-clean"), PathBuf::new())],
        &[],
        true,
        &[],
        &mut prepare,
    );
}

#[test]
fn queue_namespace_enqueue_clean_edges_snapshot() {
    insta::assert_snapshot!(queues("namespace-enqueue-clean", &["edges"]));
}

#[test]
fn commonjs_receivers() {
    crate::check_json_snapshot::assert_saved_fixture_report(
        "commonjs_receivers",
        &[("forms", fixture("commonjs-receivers"), PathBuf::new())],
        &[],
        &[],
    );
    insta::assert_snapshot!("commonjs_edges", queues("commonjs-receivers", &["edges"]));
    insta::assert_snapshot!("commonjs_options", queues_check("commonjs-receivers"));
}

#[test]
fn commonjs_default_receivers() {
    crate::check_json_snapshot::assert_saved_fixture_report(
        "commonjs_default_receivers",
        &[("forms", fixture("commonjs-default"), PathBuf::new())],
        &[],
        &[],
    );
    insta::assert_snapshot!(
        "commonjs_default_edges",
        queues("commonjs-default", &["edges"])
    );
    insta::assert_snapshot!("commonjs_default_options", queues_check("commonjs-default"));
}
