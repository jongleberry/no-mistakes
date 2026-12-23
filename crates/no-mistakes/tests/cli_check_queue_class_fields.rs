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
    crate::check_json_snapshot::assert_saved_fixture_report(
        "queue_class_fields",
        &[("forms", fixture("class-fields"), PathBuf::new())],
        &[],
        &[],
    );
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
    let root = fixture("class-fields");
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
            "check",
            "--include-diagnostics",
        ])
        .output()
        .unwrap();
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    insta::assert_snapshot!(serde_json::to_string_pretty(&report).unwrap());
}
