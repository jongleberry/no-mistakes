use std::path::PathBuf;
use std::process::Command;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/swift-test-plan/fixture")
}

#[test]
fn swift_queries_reject_mistyped_paths_and_keep_valid_empty_answers() {
    let root = root();
    for command in ["importers", "test-targets"] {
        let missing = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
            .args(["swift", command, "swift-clients/core/Sources/None.swift", "--root"])
            .arg(&root)
            .arg("--json")
            .output()
            .unwrap();
        assert_eq!(missing.status.code(), Some(2), "{missing:?}");
        assert!(String::from_utf8_lossy(&missing.stderr).contains("not a file"));
        let valid = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
            .args(["swift", command, "swift-clients/core/Sources/ExampleAPI/Endpoint.swift", "--root"])
            .arg(&root)
            .arg("--json")
            .output()
            .unwrap();
        assert!(valid.status.success(), "{valid:?}");
    }
}
