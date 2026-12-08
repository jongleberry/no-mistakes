use super::*;
use crate::job_lines;
use crate::yaml_document::Document;
use std::collections::BTreeMap;
use std::sync::Arc;

fn parse_yaml(text: &str) -> LoadedWorkflow {
    LoadedWorkflow::Value(Arc::new(serde_yaml::from_str(text).unwrap()))
}

fn parse_doc(text: &str) -> LoadedWorkflow {
    LoadedWorkflow::Document(Arc::new(Document::parse_single_with_scalars(text).unwrap()))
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
        |_| Err(CalleeError::Reason("unexpected call")),
    );
    assert!(!locations_called);
    assert!(out.findings.is_empty());
    assert!(out.advisories.is_empty());

    let empty = scan_caller_workflow(
        ".github/workflows/empty.yml",
        &LoadedWorkflow::Empty,
        Unanalyzable::Report,
        || {
            locations_called = true;
            job_lines::collect("")
        },
        |_| Err(CalleeError::Reason("unexpected call")),
    );
    assert!(!locations_called);
    assert!(empty.findings.is_empty());
    assert!(empty.advisories.is_empty());
}

#[test]
fn saved_publish_workflow_preserves_findings_and_document_parity() {
    let publish = include_str!("../../../../test-cases/rules/github-actions-reusable-workflow-permissions/fixture/main/.github/workflows/publish.yml");
    let callee_sources = [
        (
            ".github/workflows/release.yml",
            Some(include_str!("../../../../test-cases/rules/github-actions-reusable-workflow-permissions/fixture/main/.github/workflows/release.yml")),
        ),
        (
            ".github/workflows/read.yml",
            Some(include_str!("../../../../test-cases/rules/github-actions-reusable-workflow-permissions/fixture/main/.github/workflows/read.yml")),
        ),
        (
            ".github/workflows/implicit.yml",
            Some(include_str!("../../../../test-cases/rules/github-actions-reusable-workflow-permissions/fixture/main/.github/workflows/implicit.yml")),
        ),
        (
            ".github/workflows/not-callable.yml",
            Some(include_str!("../../../../test-cases/rules/github-actions-reusable-workflow-permissions/fixture/main/.github/workflows/not-callable.yml")),
        ),
        (".github/workflows/invalid-callee.yml", None),
        (
            ".github/workflows/callee-job-sequence.yml",
            Some(include_str!("../../../../test-cases/rules/github-actions-reusable-workflow-permissions/fixture/main/.github/workflows/callee-job-sequence.yml")),
        ),
        (
            ".github/workflows/callee-job-scalar.yml",
            Some(include_str!("../../../../test-cases/rules/github-actions-reusable-workflow-permissions/fixture/main/.github/workflows/callee-job-scalar.yml")),
        ),
    ];

    let build_callees = |parser: fn(&str) -> LoadedWorkflow| -> BTreeMap<&str, Result<LoadedWorkflow, CalleeError>> {
        callee_sources
            .into_iter()
            .map(|(name, source)| {
                let loaded = match source {
                    Some(text) => Ok(parser(text)),
                    None => Err(CalleeError::Reason("local workflow YAML could not be parsed")),
                };
                (name, loaded)
            })
            .collect()
    };

    let value_callees = build_callees(parse_yaml);
    let value_report = scan_caller_workflow(
        ".github/workflows/publish.yml",
        &parse_yaml(publish),
        Unanalyzable::Report,
        || job_lines::collect(publish),
        |target| {
            value_callees
                .get(target)
                .cloned()
                .unwrap_or(Err(CalleeError::Reason("local workflow was not found")))
        },
    );

    let doc_callees = build_callees(parse_doc);
    let mut doc_locations_called = false;
    let doc_report = scan_caller_workflow(
        ".github/workflows/publish.yml",
        &parse_doc(publish),
        Unanalyzable::Report,
        || {
            doc_locations_called = true;
            job_lines::collect(publish)
        },
        |target| {
            doc_callees
                .get(target)
                .cloned()
                .unwrap_or(Err(CalleeError::Reason("local workflow was not found")))
        },
    );
    assert!(!doc_locations_called);

    let mut value_findings: Vec<_> = value_report
        .findings
        .iter()
        .map(|f| (f.file.clone(), f.line, f.target.clone(), f.message.clone()))
        .collect();
    let mut doc_findings: Vec<_> = doc_report
        .findings
        .iter()
        .map(|f| (f.file.clone(), f.line, f.target.clone(), f.message.clone()))
        .collect();
    value_findings.sort();
    doc_findings.sort();
    assert_eq!(value_findings, doc_findings);

    let targets: Vec<_> = value_report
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
    assert!(value_report.advisories.is_empty());
    assert!(doc_report.advisories.is_empty());
}

#[test]
fn defaults_outside_checkout_and_non_string_jobs_respect_unanalyzable_policy() {
    let caller_text = include_str!("../../../../test-cases/rules/github-actions-reusable-workflow-permissions/fixture/main/.github/workflows/defaults.yml");
    let release_text = include_str!("../../../../test-cases/rules/github-actions-reusable-workflow-permissions/fixture/main/.github/workflows/release.yml");
    let caller = parse_yaml(caller_text);
    let release = parse_yaml(release_text);
    let advised = scan_caller_workflow(
        ".github/workflows/defaults.yml",
        &caller,
        Unanalyzable::Advise,
        || job_lines::collect(""),
        |_| Ok(release.clone()),
    );
    assert!(advised.findings.is_empty());
    assert_eq!(advised.advisories.len(), 1);
    assert!(advised.advisories[0]
        .message
        .contains("caller permissions depend on repository or event defaults"));

    let outside = scan_caller_workflow(
        ".github/workflows/defaults.yml",
        &parse_doc(caller_text),
        Unanalyzable::Report,
        || job_lines::collect(""),
        |_| Err(CalleeError::OutsideCheckout),
    );
    assert_eq!(outside.findings.len(), 1);
    assert!(outside.findings[0]
        .message
        .contains("local workflow resolves outside the checkout"));
    assert!(outside.findings[0]
        .message
        .contains("Ensure the called workflow resolves inside the checkout"));

    let ignored = scan_caller_workflow(
        ".github/workflows/weird.yml",
        &parse_yaml("jobs:\n  1:\n    uses: ./.github/workflows/release.yml\n  ok:\n    uses: ./.github/workflows/missing.yml\n"),
        Unanalyzable::Ignore,
        || job_lines::collect(""),
        |_| Err(CalleeError::Reason("local workflow was not found")),
    );
    assert!(ignored.findings.is_empty());
    assert!(ignored.advisories.is_empty());
}

#[test]
fn document_grants_match_merge_and_invalid_permission_errors() {
    let cases = [
        (
            "\"<<\": {}\njobs:\n  call:\n    uses: ./.github/workflows/release.yml\n",
            "workflow merge may supply permissions",
        ),
        (
            "permissions: read-all\njobs:\n  call:\n    \"<<\": {}\n    uses: ./.github/workflows/release.yml\n",
            "job merge may supply permissions",
        ),
        (
            "permissions:\n  unknown-scope: read\njobs:\n  call:\n    uses: ./.github/workflows/release.yml\n",
            "permissions are not fully static",
        ),
        (
            "permissions:\n  1: read\njobs:\n  call:\n    uses: ./.github/workflows/release.yml\n",
            "permissions are not fully static",
        ),
        (
            "permissions:\n  contents: admin\njobs:\n  call:\n    uses: ./.github/workflows/release.yml\n",
            "permissions are not fully static",
        ),
    ];
    let release = parse_doc(include_str!("../../../../test-cases/rules/github-actions-reusable-workflow-permissions/fixture/main/.github/workflows/release.yml"));
    for (source, expected) in cases {
        let report = scan_caller_workflow(
            ".github/workflows/caller.yml",
            &parse_doc(source),
            Unanalyzable::Report,
            || job_lines::collect(""),
            |_| Ok(release.clone()),
        );
        assert_eq!(report.findings.len(), 1, "{source}");
        assert!(
            report.findings[0].message.contains(expected),
            "{source}: {}",
            report.findings[0].message
        );
    }

    let callee_cases = [
        (
            LoadedWorkflow::Empty,
            "called workflow does not declare workflow_call",
        ),
        (
            parse_doc("on: [push, workflow_call]\njobs:\n  \"<<\": {}\n"),
            "called workflow merge may supply jobs",
        ),
    ];
    for (callee, expected) in callee_cases {
        let caller = parse_doc(
            "permissions: write-all\njobs:\n  call:\n    uses: ./.github/workflows/callee.yml\n",
        );
        let report = scan_caller_workflow(
            ".github/workflows/caller.yml",
            &caller,
            Unanalyzable::Report,
            || job_lines::collect(""),
            |_| Ok(callee.clone()),
        );
        assert_eq!(report.findings.len(), 1, "{expected}");
        assert!(
            report.findings[0].message.contains(expected),
            "{}",
            report.findings[0].message
        );
    }
}

#[test]
fn duplicate_mapping_key_detection_covers_string_primitive_null_and_complex_keys() {
    let dup_string =
        Document::parse_single_with_scalars("permissions:\n  packages: read\n  packages: write\n")
            .unwrap();
    assert_eq!(first_duplicate_mapping_key_line(&dup_string), Some(2));

    let dup_primitive = Document::parse_single_with_scalars("map:\n  1: a\n  1: b\n").unwrap();
    assert_eq!(first_duplicate_mapping_key_line(&dup_primitive), Some(2));

    let dup_null = Document::parse_single_with_scalars("map:\n  null: a\n  ~: b\n").unwrap();
    assert_eq!(first_duplicate_mapping_key_line(&dup_null), Some(2));

    let distinct =
        Document::parse_single_with_scalars("map:\n  \"1\": a\n  1: b\n  ? [x]\n  : c\n").unwrap();
    assert_eq!(first_duplicate_mapping_key_line(&distinct), None);
}
