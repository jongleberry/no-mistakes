use crate::check_json_snapshot::assert_saved_fixture_report;
use std::path::PathBuf;
use std::process::Command;

fn rules_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../test-cases/rules/gh-api-argument-safety")
}

#[test]
fn gh_api_argument_safety_json_matches_snapshot() {
    let base = rules_root();
    let shell = base.join("fixture/shell-and-workflows");
    let flags = base.join("fixture/flags-and-manifests");
    let clean = base.join("fixture/clean");
    let default_cfg = base.join("configs/default.yml");
    let advise_cfg = base.join("configs/advise.yml");
    let ignore_cfg = base.join("configs/ignore.yml");
    let include_bin_cfg = base.join("configs/include-bin.yml");
    let cases = [
        ("shell-and-workflows", shell.clone(), default_cfg.clone()),
        ("shell-advise", shell.clone(), advise_cfg.clone()),
        ("shell-ignore", shell.clone(), ignore_cfg.clone()),
        ("include-bin", shell, include_bin_cfg),
        ("flags-and-manifests", flags.clone(), default_cfg.clone()),
        ("flags-advise", flags.clone(), advise_cfg),
        ("flags-ignore", flags, ignore_cfg),
        ("clean", clean, default_cfg.clone()),
        (
            "redirects",
            base.join("fixture/redirects"),
            default_cfg.clone(),
        ),
        (
            "redirects-clean",
            base.join("fixture/redirects-clean"),
            default_cfg,
        ),
    ];
    assert_saved_fixture_report("gh_api_argument_safety", &cases, &[], &[]);
}

#[test]
fn gh_api_argument_safety_invalid_options_exit_2() {
    let base = rules_root();
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(["check", "--root"])
        .arg(base.join("fixture/clean"))
        .arg("--config")
        .arg(base.join("configs/invalid-options.yml"))
        .args(["--format", "json"])
        .output()
        .expect("run no-mistakes check");
    assert_eq!(output.status.code(), Some(2));
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("methodMessage"),
        "stderr={}",
        String::from_utf8_lossy(&output.stderr)
    );
}
