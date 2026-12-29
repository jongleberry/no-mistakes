// no-mistakes-disable-file test-correspondence: CLI subprocess test exercises the compiled no-mistakes binary
use crate::common::{run, stdout};
use no_mistakes_invocation::RepoPath;
use std::path::Path;

#[test]
fn cargo_targets_accept_explicit_library_entrypoints_without_plan_widening() {
    let fixtures = RepoPath::resolve_os_path(
        Path::new(env!("CARGO_MANIFEST_DIR")),
        "../../fixtures/test-plan",
    );
    let root = RepoPath::resolve_os_path(&fixtures, "cargo-inline-lib-target");
    let root_arg = root.to_str().unwrap();
    let output = run(&[
        "tests",
        "targets",
        "cargo",
        "--root",
        root_arg,
        "src/lib.rs",
        "--json",
    ]);
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let report: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert_eq!(report["tests"][0]["testFile"], "src/lib.rs");
    assert_eq!(
        report["tests"][0]["targets"][0]["runner_args"],
        serde_json::json!(["--manifest-path", "Cargo.toml", "-p", "duskfern", "--lib"])
    );

    let clean = RepoPath::resolve_os_path(&fixtures, "cargo-inline-lib-target-clean-twin");
    let output = run(&[
        "tests",
        "targets",
        "cargo",
        "--root",
        clean.to_str().unwrap(),
        "src/lib.rs",
        "--json",
    ]);
    assert!(output.status.success());
    let report: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert_eq!(report["tests"][0]["targets"][0]["runner_args"][4], "--lib");

    let output = run(&[
        "tests",
        "plan", "cargo",
        "--full-suite-threshold=off",
        "--root",
        root_arg,
        "--changed-file",
        "src/growth.txt",
        "--json",
    ]);
    assert!(output.status.success());
    let plan: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert_eq!(plan["selected_tests"][0]["test_file"], "src/lib.rs");
}

#[test]
fn cargo_targets_accept_explicit_binary_entrypoints_without_plan_widening() {
    let fixtures = RepoPath::resolve_os_path(
        Path::new(env!("CARGO_MANIFEST_DIR")),
        "../../fixtures/test-plan",
    );
    let root = RepoPath::resolve_os_path(&fixtures, "cargo-inline-bin-target");
    let root_arg = root.to_str().unwrap();
    let output = run(&[
        "tests",
        "targets",
        "cargo",
        "--root",
        root_arg,
        "src/main.rs",
        "--json",
    ]);
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let report: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert_eq!(report["tests"][0]["testFile"], "src/main.rs");
    assert_eq!(
        report["tests"][0]["targets"][0]["runner_args"],
        serde_json::json!([
            "--manifest-path",
            "Cargo.toml",
            "-p",
            "emberbin",
            "--bin",
            "emberbin"
        ])
    );

    let clean = RepoPath::resolve_os_path(&fixtures, "cargo-inline-bin-target-clean");
    let output = run(&[
        "tests",
        "targets",
        "cargo",
        "--root",
        clean.to_str().unwrap(),
        "tests/smoke.rs",
        "--json",
    ]);
    assert!(output.status.success());
    let report: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert_eq!(
        report["tests"][0]["targets"][0]["runner_args"],
        serde_json::json!([
            "--manifest-path",
            "Cargo.toml",
            "-p",
            "emberbin",
            "--test",
            "smoke"
        ])
    );
}
