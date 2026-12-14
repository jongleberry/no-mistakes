use crate::common::{
    load_rule_config_with_default, rel_slash, rule_dir, sort_findings, suppress_findings,
};
use no_mistakes_rule_kernel::file_diagnostics::{AnalysisDiagnostics, Unanalyzable};
use no_mistakes_rules_actions::env_policy::{check_parsed, compile, Options, RULE_ID};
use serde_yaml::Value;
use std::path::Path;

fn run_env_policy(root: &Path, files: &[&str], config_name: &str) -> AnalysisDiagnostics {
    let config_path = rule_dir(RULE_ID).join("configs").join(config_name);
    let (opts, _, policy_mode): (Options, _, _) =
        load_rule_config_with_default(&config_path, RULE_ID, Unanalyzable::Advise);
    let compiled = compile(&opts).unwrap();
    let mut output = AnalysisDiagnostics::default();
    for rel in files {
        let path = root.join(rel);
        let source = std::fs::read_to_string(&path).unwrap();
        let trimmed = source.trim_start_matches('\u{feff}');
        let Ok(value) = serde_yaml::from_str::<Value>(trimmed) else {
            continue;
        };
        let (findings, undecidable) =
            check_parsed(&rel_slash(root, &path), trimmed, &value, &compiled);
        output.findings.extend(findings);
        for item in undecidable {
            output.unanalyzable(policy_mode, item);
        }
    }
    suppress_findings(root, &mut output.findings);
    suppress_findings(root, &mut output.advisories);
    sort_findings(&mut output.findings);
    sort_findings(&mut output.advisories);
    output
}

#[test]
fn expression_values_are_unanalyzable_not_mismatches() {
    let root = rule_dir(RULE_ID).join("fixture/violations");
    let files = [".github/workflows/ci.yml"];
    let out = run_env_policy(&root, &files, "policy.yml");
    let advised: Vec<_> = out.advisories.iter().map(|f| f.line).collect();
    assert_eq!(advised, [15, 30]);
    assert!(out.advisories[0]
        .message
        .contains("cannot be checked statically"));
    assert!(out.findings.iter().all(|f| f.line != 15 && f.line != 30));
    assert!(out.findings.iter().any(|f| f.line == 23));

    let out = run_env_policy(&root, &files, "report.yml");
    assert!(out.advisories.is_empty());
    assert!(out.findings.iter().any(|f| f.line == 15));

    let out = run_env_policy(&root, &files, "ignore.yml");
    assert!(out.advisories.is_empty() && out.findings.iter().all(|f| f.line != 15));
}

#[test]
fn non_mapping_env_is_unanalyzable_not_silently_skipped() {
    let root = rule_dir(RULE_ID).join("fixture/dynamic-env");
    let files = [".github/workflows/ci.yml"];
    let out = run_env_policy(&root, &files, "policy.yml");
    assert!(out.findings.is_empty(), "{:?}", out.findings);
    let advised: Vec<_> = out.advisories.iter().map(|f| f.line).collect();
    assert_eq!(advised, [6, 9]);
    assert!(out.advisories[0].message.contains("fromJSON(vars.JOB_ENV)"));

    let report = run_env_policy(&root, &files, "report.yml");
    assert!(report.advisories.is_empty());
    assert_eq!(
        report.findings.iter().map(|f| f.line).collect::<Vec<_>>(),
        [6, 9]
    );

    let ignore = run_env_policy(&root, &files, "ignore.yml");
    assert!(ignore.findings.is_empty() && ignore.advisories.is_empty());
}

#[test]
fn non_mapping_workflow_and_composite_scopes_are_unanalyzable() {
    let root = rule_dir(RULE_ID).join("fixture/non-mapping-scopes");
    let files = [
        ".github/workflows/jobs.yml",
        ".github/workflows/shapes.yml",
        ".github/actions/opaque/action.yml",
    ];
    let advised = run_env_policy(&root, &files, "policy.yml");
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
    let report = run_env_policy(&root, &files, "report.yml");
    assert!(report.advisories.is_empty());
    assert_eq!(report.findings.len(), 5);
    let ignore = run_env_policy(&root, &files, "ignore.yml");
    assert!(ignore.findings.is_empty() && ignore.advisories.is_empty());
}
