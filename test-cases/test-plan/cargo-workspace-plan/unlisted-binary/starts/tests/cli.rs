use std::process::Command;

#[test]
fn runs_tool() {
    let out = Command::new("cargo")
        .args(["run", "-q", "-p", "tool"])
        .output()
        .unwrap();
    assert!(out.status.success());
}
