use super::*;

#[test]
fn alias_copy_budget_accounts_for_scalar_bytes_before_materializing() {
    let root = crate::test_support::rule_fixture_root(RULE_ID);
    let source = std::fs::read_to_string(root.join("matrix/copy-budget.yml")).unwrap();
    let doc = Document::parse_single_with_scalars(&source).ok().unwrap();
    let root = doc.roots()[0];
    let budget = std::mem::size_of::<Value>() + 32;
    let short = doc.field(root, "short").unwrap();
    let long = doc.field(root, "long").unwrap();
    let mut remaining = budget;
    assert_eq!(
        value(&doc, short, 0, &mut remaining),
        Ok(Value::String("tiny".into()))
    );
    assert_eq!(remaining, 28);
    let mut remaining = budget;
    assert_eq!(
        value(&doc, long, 0, &mut remaining),
        Err(ProjectionError::BudgetExceeded)
    );
    assert_eq!(remaining, budget);
}

#[test]
fn runner_projection_handles_mappings_arrays_and_only_relevant_matrix_fields() {
    use crate::codebase::rules::github_actions_runner_policy::matrix::{resolve_runs_on, RunsOn};

    let root = crate::test_support::rule_fixture_root(RULE_ID);
    let source = std::fs::read_to_string(root.join("matrix/projection.yml")).unwrap();
    let doc = Document::parse_single_with_scalars(&source).ok().unwrap();
    let root = doc.roots()[0];
    let project = |name: &str| {
        let job = doc.field(root, name).unwrap();
        let runner = doc.field(job, "runs-on").unwrap();
        runner_values(&doc, job, runner).map(|projection| match projection {
            RunnerValues::Projected(job, runner) => (job, runner),
            RunnerValues::LiteralWithUnknownMembership(_) => {
                panic!("unexpected matrix projection limit")
            }
        })
    };
    for name in ["direct-array", "labels-array", "labels-expression"] {
        let (job, runner) = project(name).unwrap();
        assert!(
            matches!(resolve_runs_on(&job, &runner), RunsOn::Array),
            "{name}"
        );
    }
    for (name, reason) in [
        ("group-only", "uses a mapping"),
        ("missing-strategy", "missing or not a static mapping"),
        ("missing-matrix", "missing or not a static mapping"),
        ("merged-strategy", "uses a YAML merge key"),
    ] {
        let (job, runner) = project(name).unwrap();
        assert!(
            matches!(resolve_runs_on(&job, &runner), RunsOn::Unanalyzable(detail) if detail.contains(reason)),
            "{name}"
        );
    }
    let (job, runner) = project("matrix-with-scalar-values").unwrap();
    let RunsOn::Labels(labels) = resolve_runs_on(&job, &runner) else {
        panic!("expected static runner labels");
    };
    assert_eq!(
        labels.into_iter().collect::<Vec<_>>(),
        ["fleet-1.5false", "fleet-1.5true"]
    );
    let (job, runner) = project("binary-looking-label").unwrap();
    let RunsOn::Labels(labels) = resolve_runs_on(&job, &runner) else {
        panic!("expected static runner labels");
    };
    assert_eq!(
        labels.into_iter().collect::<Vec<_>>(),
        [
            "fleet-+0x10",
            "fleet--0o10",
            "fleet--1",
            "fleet-0b10",
            "fleet-10",
            "fleet-16",
            "fleet-8"
        ]
    );
    for name in ["duplicate-axis", "linked-cycle"] {
        assert!(project(name).is_err(), "{name}");
    }
    for (name, reason) in [
        (
            "repeated-matrix-field",
            "`strategy` repeats the `matrix` key",
        ),
        (
            "repeated-labels-field",
            "`runs-on` repeats the `labels` key",
        ),
    ] {
        assert_eq!(project(name).unwrap_err(), reason);
    }
}

#[test]
fn literal_runner_membership_depends_on_matrix_survival() {
    use crate::codebase::rules::github_actions_runner_policy::matrix::{resolve_runs_on, RunsOn};
    use std::collections::BTreeSet;

    let root = crate::test_support::rule_fixture_root(RULE_ID);
    let source = std::fs::read_to_string(root.join("matrix/projection.yml")).unwrap();
    let doc = Document::parse_single_with_scalars(&source).ok().unwrap();
    let root = doc.roots()[0];
    let resolve = |name| {
        let job = doc.field(root, name).unwrap();
        let runner = doc.field(job, "runs-on").unwrap();
        let RunnerValues::Projected(projected, runner) = runner_values(&doc, job, runner).unwrap()
        else {
            panic!("expected a complete projection for {name}");
        };
        resolve_runs_on(&projected, &runner)
    };
    assert!(
        matches!(resolve("literal-matrix-excluded"), RunsOn::Labels(labels) if labels.is_empty())
    );
    for name in [
        "literal-matrix-uncertain-with-survivor",
        "literal-matrix-uncertain-with-include",
        "literal-strategy-without-matrix",
    ] {
        assert!(
            matches!(resolve(name), RunsOn::Labels(labels)
            if labels == BTreeSet::from(["fleet-small".to_owned()])),
            "{name}"
        );
    }
    for (name, expected) in [
        ("literal-invalid-include", "non-mapping entry"),
        ("literal-unresolved-include", "not a static sequence"),
    ] {
        assert!(
            matches!(resolve(name), RunsOn::Partial { labels, reason }
            if labels == BTreeSet::from(["fleet-small".to_owned()]) && reason.contains(expected)),
            "{name}"
        );
    }
    let malformed = doc.field(root, "literal-malformed-strategy").unwrap();
    let runner = doc.field(malformed, "runs-on").unwrap();
    assert_eq!(
        runner_values(&doc, malformed, runner).unwrap_err(),
        "`strategy` is not a mapping"
    );
    for (name, expected) in [
        ("literal-matrix-uncertain", "exclude"),
        ("literal-strategy-merge", "YAML merge key"),
    ] {
        assert!(
            matches!(resolve(name), RunsOn::LiteralWithUnknownMembership { label, reason }
            if label == "fleet-small" && reason.contains(expected)),
            "{name}"
        );
    }
}

#[test]
fn workflow_loader_reports_missing_paths_and_read_errors() {
    let root = crate::test_support::rule_fixture_root(RULE_ID);
    let missing = root.join("absent-workflow-test-path");
    let sources = crate::codebase::ts_source::SourceStore::new(std::sync::Arc::new(
        crate::codebase::ts_source::FileInventory::from_paths(&[]),
    ));
    for (root, path) in [(&missing, &missing), (&root, &missing), (&root, &root)] {
        let error = load(root, path, &sources)
            .err()
            .expect("workflow load must fail");
        assert!(error.message.contains("cannot read source"), "{error:?}");
    }
}

#[cfg(unix)]
#[test]
fn workflow_loader_rejects_outside_symlink_before_reading() {
    use crate::codebase::rules::github_actions_runner_policy::{
        options::{compile, Options},
        scan::scan_workflow,
    };
    use crate::codebase::ts_source::{FileInventory, SourceStore};
    use crate::config::v2::Unanalyzable;
    use std::sync::Arc;

    let root = crate::test_support::rule_fixture_root(RULE_ID).join("symlink-root");
    let outside = root.join(".github/workflows/outside.yml");
    let inside = root.join(".github/workflows/inside.yml");
    let sources = SourceStore::new(Arc::new(FileInventory::from_paths(&[
        outside.clone(),
        inside.clone(),
    ])));
    let err = load(&root, &outside, &sources)
        .err()
        .expect("outside symlink must be rejected");
    assert!(err.message.contains("outside the checkout"));
    assert!(!err.message.contains("external-secret"));
    assert_eq!(sources.physical_read_count(), 0);
    let opts = compile(Options::default()).unwrap();
    for (policy, findings, advisories) in [
        (Unanalyzable::Report, 1, 0),
        (Unanalyzable::Advise, 0, 1),
        (Unanalyzable::Ignore, 0, 0),
    ] {
        let scan = scan_workflow(
            &root,
            &outside,
            ".github/workflows/outside.yml",
            &sources,
            &opts,
            policy,
        );
        assert!(scan.unresolved_workflow);
        assert_eq!(scan.diagnostics.findings.len(), findings);
        assert_eq!(scan.diagnostics.advisories.len(), advisories);
        assert_eq!(sources.physical_read_count(), 0);
    }
    assert!(load(&root, &inside, &sources).is_ok());
    let opts = compile(Options {
        allowed_labels: Some(vec!["other".into()]),
        ..Options::default()
    })
    .unwrap();
    let scan = scan_workflow(
        &root,
        &inside,
        ".github/workflows/inside.yml",
        &sources,
        &opts,
        Unanalyzable::Report,
    );
    assert_eq!(scan.diagnostics.findings.len(), 1);
    assert_eq!(
        scan.diagnostics.findings[0].file,
        ".github/workflows/inside.yml"
    );
    assert_eq!(sources.physical_read_count(), 1);
}

#[test]
fn unsupported_matrix_projection_keeps_literal_runs_on_label() {
    let deep = format!(
        "jobs:\n  build:\n    runs-on: fleet-denied\n    strategy:\n      matrix:\n        v: {}1{}\n",
        "[".repeat(130),
        "]".repeat(130),
    );
    let doc = Document::parse_single_with_scalars(&deep).ok().unwrap();
    let root = doc.roots()[0];
    let jobs = doc.field(root, "jobs").unwrap();
    let job = doc.field(jobs, "build").unwrap();
    let runner = doc.field(job, "runs-on").unwrap();
    assert!(matches!(
        runner_values(&doc, job, runner),
        Ok(RunnerValues::LiteralWithUnknownMembership(ref label)) if label == "fleet-denied"
    ));
}
