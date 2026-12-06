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
fn expression_values_are_unanalyzable_not_mismatches() {
    let root = rule_root().join("fixture/violations");
    let files = [root.join(".github/workflows/ci.yml")];
    let sources = crate::codebase::rules::source_store_for_files(&files);
    let out =
        diagnostics_with_files_and_sources(&root, &config("policy.yml"), &files, &sources, false)
            .unwrap();
    let advised: Vec<_> = out.advisories.iter().map(|f| f.line).collect();
    assert_eq!(advised, [15, 30]);
    assert!(out.advisories[0]
        .message
        .contains("cannot be checked statically"));
    assert!(out.findings.iter().all(|f| f.line != 15 && f.line != 30));
    assert!(out.findings.iter().any(|f| f.line == 23));
    let report = config("report.yml");
    let out = diagnostics_with_files_and_sources(&root, &report, &files, &sources, false).unwrap();
    assert!(out.advisories.is_empty());
    assert!(out.findings.iter().any(|f| f.line == 15));
    let ignore = config("ignore.yml");
    let out = diagnostics_with_files_and_sources(&root, &ignore, &files, &sources, false).unwrap();
    assert!(out.advisories.is_empty() && out.findings.iter().all(|f| f.line != 15));
}

#[test]
fn non_mapping_env_is_unanalyzable_not_silently_skipped() {
    let root = rule_root().join("fixture/dynamic-env");
    let files = [root.join(".github/workflows/ci.yml")];
    let sources = crate::codebase::rules::source_store_for_files(&files);
    let out =
        diagnostics_with_files_and_sources(&root, &config("policy.yml"), &files, &sources, false)
            .unwrap();
    assert!(out.findings.is_empty(), "{:?}", out.findings);
    let advised: Vec<_> = out.advisories.iter().map(|f| f.line).collect();
    assert_eq!(advised, [6, 9]);
    assert!(out.advisories[0].message.contains("fromJSON(vars.JOB_ENV)"));
    let report =
        diagnostics_with_files_and_sources(&root, &config("report.yml"), &files, &sources, false)
            .unwrap();
    assert!(report.advisories.is_empty());
    assert_eq!(
        report.findings.iter().map(|f| f.line).collect::<Vec<_>>(),
        [6, 9]
    );
    let ignore =
        diagnostics_with_files_and_sources(&root, &config("ignore.yml"), &files, &sources, false)
            .unwrap();
    assert!(ignore.findings.is_empty() && ignore.advisories.is_empty());
}

#[test]
fn non_mapping_workflow_and_composite_scopes_are_unanalyzable() {
    let root = rule_root().join("fixture/non-mapping-scopes");
    let files = [
        root.join(".github/workflows/jobs.yml"),
        root.join(".github/workflows/shapes.yml"),
        root.join(".github/actions/opaque/action.yml"),
    ];
    let sources = crate::codebase::rules::source_store_for_files(&files);
    let advised =
        diagnostics_with_files_and_sources(&root, &config("policy.yml"), &files, &sources, false)
            .unwrap();
    assert!(advised.findings.is_empty(), "{:?}", advised.findings);
    let lines: Vec<_> = advised
        .advisories
        .iter()
        .map(|f| (f.file.as_str(), f.line))
        .collect();
    assert_eq!(
        lines,
        [
            (".github/actions/opaque/action.yml", 4),
            (".github/workflows/jobs.yml", 3),
            (".github/workflows/shapes.yml", 4),
            (".github/workflows/shapes.yml", 7),
            (".github/workflows/shapes.yml", 11),
        ]
    );
    let report =
        diagnostics_with_files_and_sources(&root, &config("report.yml"), &files, &sources, false)
            .unwrap();
    assert!(report.advisories.is_empty());
    assert_eq!(report.findings.len(), 5);
    let ignore =
        diagnostics_with_files_and_sources(&root, &config("ignore.yml"), &files, &sources, false)
            .unwrap();
    assert!(ignore.findings.is_empty() && ignore.advisories.is_empty());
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
        let out =
            diagnostics_with_files_and_sources(&root, &config("policy.yml"), &[file], &sources, false)
                .unwrap();
        assert!(out.findings.is_empty(), "{case}: {:?}", out.findings);
    }
}

#[test]
fn explicit_include_and_scalar_forms() {
    let root = rule_root().join("fixture/violations");
    let file = root.join(".github/workflows/ci.yml");
    let sources = crate::codebase::rules::source_store_for_files(std::slice::from_ref(&file));
    let out =
        diagnostics_with_files_and_sources(&root, &config("include.yml"), &[file], &sources, false)
            .unwrap();
    assert_eq!(out.findings.len(), 1, "{:?}", out.findings);
}
