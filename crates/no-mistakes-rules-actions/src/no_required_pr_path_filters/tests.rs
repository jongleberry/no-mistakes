use super::{
    check_parsed, collect_option_errors, unanalyzable, validate_configured_workflows, Options,
    RULE_ID,
};
use crate::yaml_document::Document;
use serde_yaml::Value;
use std::collections::BTreeSet;

fn check_yaml(rel: &str, yaml: &str) -> Vec<(usize, Option<String>, String)> {
    let value: Value = serde_yaml::from_str(yaml).expect("parse workflow yaml");
    let doc = Document::parse(yaml);
    check_parsed(rel, &value, doc.as_ref())
        .into_iter()
        .map(|finding| (finding.line, finding.target, finding.message))
        .collect()
}

#[test]
fn flags_pr_path_filters_and_allows_unfiltered_triggers() {
    let yaml = "on:\n  push:\n  pull_request:\n    paths:\n      - src/**\n  pull_request_target:\n    paths-ignore:\n      - docs/**\n";
    let findings = check_yaml(".github/workflows/ci.yml", yaml);
    assert_eq!(findings.len(), 2);
    assert_eq!(findings[0].0, 4);
    assert_eq!(findings[0].1.as_deref(), Some("on.pull_request.paths"));
    assert_eq!(findings[1].0, 7);
    assert_eq!(
        findings[1].1.as_deref(),
        Some("on.pull_request_target.paths-ignore")
    );

    assert!(check_yaml(".github/workflows/ci.yml", "on: pull_request\n").is_empty());
    assert!(check_yaml(".github/workflows/ci.yml", "on: [pull_request, push]\n").is_empty());
    assert!(check_yaml(".github/workflows/ci.yml", "on:\n  pull_request:\n").is_empty());
}

#[test]
fn reports_unanalyzable_trigger_shapes_and_aliases() {
    assert_eq!(
        check_yaml(".github/workflows/ci.yml", "- item\n")[0]
            .1
            .as_deref(),
        Some("unanalyzable")
    );
    assert_eq!(
        check_yaml(".github/workflows/ci.yml", "on:\n  - 1\n")[0]
            .1
            .as_deref(),
        Some("unanalyzable")
    );
    assert_eq!(
        check_yaml(".github/workflows/ci.yml", "on: 42\n")[0]
            .1
            .as_deref(),
        Some("unanalyzable")
    );
    assert_eq!(
        check_yaml(
            ".github/workflows/ci.yml",
            "x-base: &b\n  paths: [a]\non:\n  pull_request: *b\n"
        )[0]
        .0,
        4
    );
    let u = unanalyzable(".github/workflows/ci.yml", 2, "(test)".into(), "Fix it");
    assert_eq!(u.rule, RULE_ID);
    assert_eq!(u.line, 2);
}

#[test]
fn collects_option_errors_and_validates_configured_workflows() {
    let mut errors = BTreeSet::new();
    collect_option_errors(&Options::default(), &mut errors);
    assert_eq!(errors.len(), 1);

    let mut invalid_errors = BTreeSet::new();
    collect_option_errors(
        &Options {
            workflows: vec![
                ".github/workflows/*.yml".into(),
                ".github/workflows/nested/ci.yml".into(),
                "scripts/ci.yml".into(),
            ],
        },
        &mut invalid_errors,
    );
    assert_eq!(invalid_errors.len(), 3);

    let configured: BTreeSet<String> = [
        ".github/workflows/a.yml".into(),
        ".github/workflows/b.yml".into(),
    ]
    .into();
    let present: BTreeSet<String> = [".github/workflows/a.yml".into()].into();
    let selected = BTreeSet::new();
    let err = validate_configured_workflows(&configured, &present, &selected)
        .unwrap_err()
        .to_string();
    assert!(err.contains("matched no workflow file: .github/workflows/b.yml"));
    assert!(err.contains("excluded by config: .github/workflows/a.yml"));
}
