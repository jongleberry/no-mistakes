mod common;
use common::repo_root;
use std::fs;

proptest! {
    #[test]
    fn generated(n in 0..10) {
        let _ = fs::read_dir(env!("CARGO_MANIFEST_DIR"));
    }
}

#[test]
fn wrapped() {
    wrap! {
        let root = std::env::current_dir().unwrap();
        let _ = fs::read_dir(root);
    }
    let _ = fs::read_dir(repo_root());
    let _ = WalkDir::new(common::repo_root());
    generate_impacted_checks(repo_root());
    let _ = std::process::Command::new("no-mistakes")
        .arg("check").arg("--root").arg(common::repo_root());
}

#[test]
fn unknown_format_keeps_live_cwd() {
    let _ = std::process::Command::new("no-mistakes")
        .arg("check").arg("--format").arg(common::output_format())
        .current_dir(env!("CARGO_MANIFEST_DIR")).output();
}
