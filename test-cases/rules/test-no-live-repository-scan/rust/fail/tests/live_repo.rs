use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .to_path_buf()
}

#[test]
fn scans_live_repo_via_builtin_and_helper() {
    let _ = fs::read_dir(repo_root());
    // no-mistakes-disable-next-line test-no-live-repository-scan
    let _ = fs::read_dir(repo_root());
}

#[test]
fn scans_live_repo_via_entrypoint_and_subprocess() {
    let cwd = std::env::current_dir().unwrap();
    generate_impacted_checks(&cwd, &[]);
    let mut cmd = Command::new("no-mistakes");
    cmd.arg("check").arg("--root").arg(repo_root());
}

fn generate_impacted_checks(_: &Path, _: &[&str]) {}
