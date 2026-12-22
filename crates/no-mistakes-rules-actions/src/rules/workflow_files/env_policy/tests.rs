use super::diagnostics_with_files_and_sources;
use crate::env_policy::{Options, RULE_ID};
use crate::rules::tests::{TestActionsHost, TestConfig};
use std::path::PathBuf;

fn rule_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/github-actions-env-policy")
}

fn config(name: &str) -> TestConfig {
    let path = rule_root().join("configs").join(name);
    serde_yaml::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

#[test]
fn options_type_stays_reexported_for_validation() {
    let opts: Options = serde_yaml::from_str("required: {A: x}").unwrap();
    assert_eq!(opts.required.len(), 1);
    assert_eq!(RULE_ID, "github-actions-env-policy");
}

#[test]
fn invalid_yaml_and_file_directive_report_nothing() {
    let cfg = config("policy.yml");
    for case in ["invalid", "disabled-file"] {
        let root = rule_root().join("fixture").join(case);
        let file = root.join(".github/workflows/ci.yml");
        let host = TestActionsHost::new(&root, &cfg);
        let out = diagnostics_with_files_and_sources(&host, &[file], false).unwrap();
        assert!(out.findings.is_empty(), "{case}: {:?}", out.findings);
    }
}

#[test]
fn explicit_include_and_scalar_forms() {
    let cfg = config("include.yml");
    let root = rule_root().join("fixture/violations");
    let file = root.join(".github/workflows/ci.yml");
    let host = TestActionsHost::new(&root, &cfg);
    let out = diagnostics_with_files_and_sources(&host, &[file], false).unwrap();
    assert_eq!(out.findings.len(), 1, "{:?}", out.findings);
}

#[test]
fn unused_policy_reads_tracked_script_files_through_the_host() {
    let cfg = config("unused.yml");
    let root = rule_root().join("fixture/unused");
    let file = root.join(".github/workflows/readers.yml");
    let mut host = TestActionsHost::new(&root, &cfg);
    host.git_index = [
        ".github/workflows/called.yml",
        ".github/actions/read-composite/action.yml",
        ".github/actions/read-js/action.yml",
        "scripts/read.sh",
        "scripts/read.js",
        "scripts/read.py",
        "scripts/read.ts",
    ]
    .into_iter()
    .map(|path| root.join(path))
    .collect();
    let out = diagnostics_with_files_and_sources(&host, &[file], false).unwrap();
    assert!(
        out.findings
            .iter()
            .all(|finding| !finding.message.contains("J_SCRIPT_SH")),
        "{:?}",
        out.findings
    );
}
