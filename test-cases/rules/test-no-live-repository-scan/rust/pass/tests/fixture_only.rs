use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn fixture_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/sample")
}

#[test]
fn reads_only_saved_fixtures() {
    let dir = fixture_root();
    let _ = fs::read_dir(&dir);
    let _ = WalkDir::new(&dir);
    generate_impacted_checks(&dir, &[]);
    PreparedGenericChecks::new(&dir, &[]);
    let _ = Command::new("no-mistakes").args(["check", "--root"]).arg(&dir);
}

struct WalkDir;
impl WalkDir {
    fn new(_: &Path) {}
}
fn generate_impacted_checks(_: &Path, _: &[&str]) {}
struct PreparedGenericChecks;
impl PreparedGenericChecks {
    fn new(_: &Path, _: &[&str]) {}
}

wrap! {
    #[test]
    fn saved() {
        let _ = fs::read_dir(fixture_root().parent().unwrap());
    }
}
