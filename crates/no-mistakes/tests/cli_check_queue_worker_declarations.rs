//! A processor declared before its worker, which the walk has not recorded yet
//! when it reads the processor.
use std::{path::PathBuf, process::Command};

#[test]
fn queue_processors_declared_before_their_workers_are_read() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/queue-ast-hop/worker-declarations/fixture");
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(["--lock-timeout", "0", "--jobs", "1", "queues", "--root"])
        .arg(&root)
        .args(["--format", "json", "check", "--include-diagnostics"])
        .output()
        .unwrap();
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(!stderr.contains("panicked"), "{stderr}");
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    insta::assert_snapshot!(serde_json::to_string_pretty(&report).unwrap());
}
