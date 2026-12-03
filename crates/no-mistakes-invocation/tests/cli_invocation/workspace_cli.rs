use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;

pub(super) fn selected() -> Option<PathBuf> {
    static BUILT_CLI: OnceLock<PathBuf> = OnceLock::new();
    std::env::var_os("NO_MISTAKES_WORKSPACE_VALIDATION")
        .filter(|value| value == "1")
        .map(|_| BUILT_CLI.get_or_init(from_cargo).clone())
}

fn from_cargo() -> PathBuf {
    let output = Command::new(env!("CARGO"))
        .args(["metadata", "--locked", "--no-deps", "--format-version", "1"])
        .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
        .output()
        .expect("Cargo should report its workspace layout");
    assert!(
        output.status.success(),
        "Cargo metadata failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let layout: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("Cargo metadata should be JSON");
    let build_dir = Path::new(
        layout["build_directory"]
            .as_str()
            .expect("Cargo build directory"),
    );
    let target_dir = Path::new(
        layout["target_directory"]
            .as_str()
            .expect("Cargo target directory"),
    );
    // Cargo puts the integration-test temp directory under the matching compilation target.
    let test_layout = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .parent()
        .and_then(|test_dir| test_dir.strip_prefix(build_dir).ok())
        .expect("Cargo test layout should be inside its build directory");
    let executable = format!("no-mistakes{}", std::env::consts::EXE_SUFFIX);
    target_dir.join(test_layout).join("debug").join(executable)
}
