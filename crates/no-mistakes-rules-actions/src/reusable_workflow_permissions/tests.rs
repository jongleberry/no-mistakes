use super::*;
use crate::job_lines;
use std::collections::BTreeMap;

fn parse_yaml(text: &str) -> Arc<Value> {
    Arc::new(serde_yaml::from_str(text).unwrap())
}

#[test]
fn rule_id_options_and_jobless_early_return_are_stable() {
    assert_eq!(RULE_ID, "github-actions-reusable-workflow-permissions");
    let _: Options = serde_yaml::from_str("{}").unwrap();
    assert!(serde_yaml::from_str::<Options>("unexpected: true").is_err());

    let mut locations_called = false;
    let out = scan_caller_workflow(
        ".github/workflows/empty.yml",
        &parse_yaml("on: push\n"),
        Unanalyzable::Report,
        || {
            locations_called = true;
            job_lines::collect("")
        },
        |_| Err("unexpected call"),
    );
    assert!(!locations_called);
    assert!(out.findings.is_empty());
    assert!(out.advisories.is_empty());
}

#[test]
fn saved_publish_workflow_preserves_findings_and_unanalyzable_reasons() {
    let publish = include_str!("../../../../test-cases/rules/github-actions-reusable-workflow-permissions/fixture/main/.github/workflows/publish.yml");
    let callees = BTreeMap::from([
        (
            ".github/workflows/release.yml",
            Ok(parse_yaml(include_str!("../../../../test-cases/rules/github-actions-reusable-workflow-permissions/fixture/main/.github/workflows/release.yml"))),
        ),
        (
            ".github/workflows/read.yml",
            Ok(parse_yaml(include_str!("../../../../test-cases/rules/github-actions-reusable-workflow-permissions/fixture/main/.github/workflows/read.yml"))),
        ),
        (
            ".github/workflows/implicit.yml",
            Ok(parse_yaml(include_str!("../../../../test-cases/rules/github-actions-reusable-workflow-permissions/fixture/main/.github/workflows/implicit.yml"))),
        ),
        (
            ".github/workflows/not-callable.yml",
            Ok(parse_yaml(include_str!("../../../../test-cases/rules/github-actions-reusable-workflow-permissions/fixture/main/.github/workflows/not-callable.yml"))),
        ),
        (
            ".github/workflows/invalid-callee.yml",
            Err("local workflow YAML could not be parsed"),
        ),
        (
            ".github/workflows/callee-job-sequence.yml",
            Ok(parse_yaml(include_str!("../../../../test-cases/rules/github-actions-reusable-workflow-permissions/fixture/main/.github/workflows/callee-job-sequence.yml"))),
        ),
        (
            ".github/workflows/callee-job-scalar.yml",
            Ok(parse_yaml(include_str!("../../../../test-cases/rules/github-actions-reusable-workflow-permissions/fixture/main/.github/workflows/callee-job-scalar.yml"))),
        ),
    ]);

    let caller = parse_yaml(publish);
    let report = scan_caller_workflow(
        ".github/workflows/publish.yml",
        &caller,
        Unanalyzable::Report,
        || job_lines::collect(publish),
        |target| {
            callees
                .get(target)
                .cloned()
                .unwrap_or(Err("local workflow was not found"))
        },
    );
    let targets: Vec<_> = report
        .findings
        .iter()
        .filter_map(|f| f.target.as_deref().map(|t| (t, f.line)))
        .collect();
    assert_eq!(
        targets,
        [
            ("inherited-insufficient", 7),
            ("explicit-replacement", 9),
            ("read-all-cannot-mint-token", 23),
            ("missing-local", 29),
            ("dynamic-grant", 31),
            ("suppressed", 37),
            ("not-callable", 39),
            ("malformed-callee", 41),
            ("malformed-callee-jobs", 43),
            ("malformed-callee-job", 45),
        ]
    );
    assert!(report.advisories.is_empty());
}

#[test]
fn defaults_and_non_string_jobs_respect_unanalyzable_policy() {
    let caller = parse_yaml(include_str!("../../../../test-cases/rules/github-actions-reusable-workflow-permissions/fixture/main/.github/workflows/defaults.yml"));
    let release = parse_yaml(include_str!("../../../../test-cases/rules/github-actions-reusable-workflow-permissions/fixture/main/.github/workflows/release.yml"));
    let advised = scan_caller_workflow(
        ".github/workflows/defaults.yml",
        &caller,
        Unanalyzable::Advise,
        || job_lines::collect(""),
        |_| Ok(Arc::clone(&release)),
    );
    assert!(advised.findings.is_empty());
    assert_eq!(advised.advisories.len(), 1);
    assert!(advised.advisories[0]
        .message
        .contains("caller permissions depend on repository or event defaults"));

    let ignored = scan_caller_workflow(
        ".github/workflows/weird.yml",
        &parse_yaml("jobs:\n  1:\n    uses: ./.github/workflows/release.yml\n  ok:\n    uses: ./.github/workflows/missing.yml\n"),
        Unanalyzable::Ignore,
        || job_lines::collect(""),
        |_| Err("local workflow was not found"),
    );
    assert!(ignored.findings.is_empty());
    assert!(ignored.advisories.is_empty());
}
