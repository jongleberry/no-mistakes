// no-mistakes-disable-file test-correspondence: CLI subprocess test exercises the compiled no-mistakes binary
use super::{cargo_workspace_fixture, selected_files};

#[test]
fn custom_cargo_home_keeps_indirect_reader() {
    let root = cargo_workspace_fixture().with_file_name("config-home");
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .env("CARGO_HOME", root.with_file_name("custom-home"))
        .args(["tests", "plan", "cargo", "--full-suite-threshold=off", "--root"])
        .arg(&root)
        .args(["--changed-file", "fixtures/data.txt", "--format", "json"])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let plan = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(
        selected_files(&plan),
        ["tests/exact.rs", "tests/indirect.rs"]
    );
    assert_eq!(plan["fallback_triggered"], true);
    insta::assert_snapshot!("custom-home", serde_json::to_string_pretty(&plan).unwrap());
}
