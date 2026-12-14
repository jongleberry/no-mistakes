use super::{diagnostics_with_files_and_sources, Options, RULE_ID};
use crate::config::v2::NoMistakesConfig;
use std::path::PathBuf;

fn rule_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/github-actions-env-policy")
}

fn config(name: &str) -> NoMistakesConfig {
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
    for case in ["invalid", "disabled-file"] {
        let root = rule_root().join("fixture").join(case);
        let file = root.join(".github/workflows/ci.yml");
        let sources = crate::codebase::rules::source_store_for_files(std::slice::from_ref(&file));
        let out = diagnostics_with_files_and_sources(
            &root,
            &config("policy.yml"),
            &[file],
            &sources,
            false,
        )
        .unwrap();
        assert!(out.findings.is_empty(), "{case}: {:?}", out.findings);
    }
}

#[test]
fn explicit_include_and_scalar_forms() {
    let root = rule_root().join("fixture/violations");
    let file = root.join(".github/workflows/ci.yml");
    let sources = crate::codebase::rules::source_store_for_files(std::slice::from_ref(&file));
    let out = diagnostics_with_files_and_sources(
        &root,
        &config("include.yml"),
        &[file],
        &sources,
        false,
    )
    .unwrap();
    assert_eq!(out.findings.len(), 1, "{:?}", out.findings);
}
