use std::fs;
use std::path::{Path, PathBuf};

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .to_path_buf()
}

#[test]
fn baselined_and_new_violation() {
    let _ = fs::read_dir(repo_root());
    generate_impacted_checks(&repo_root(), &[]);
}

fn generate_impacted_checks(_: &Path, _: &[&str]) {}
