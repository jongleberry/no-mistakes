use std::path::PathBuf;
use std::process::Command;

#[test]
fn postgres_supplement_preserves_index_identity_and_implicit_generated_casts() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/postgres-catalog-supplement/index-and-generated");
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(["check", "--root"])
        .arg(&root)
        .args(["--config", "index-and-generated.yml", "--format", "json"])
        .output()
        .expect("run no-mistakes check");
    assert!(
        output.status.success(),
        "stderr={}\nstdout={}",
        String::from_utf8_lossy(&output.stderr),
        String::from_utf8_lossy(&output.stdout)
    );
    let report: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("valid JSON output");
    assert!(report["rules"].as_array().unwrap().is_empty());
    assert!(report["warnings"].as_array().unwrap().is_empty());
}
