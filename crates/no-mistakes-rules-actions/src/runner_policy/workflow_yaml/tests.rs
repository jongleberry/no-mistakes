use super::*;
use crate::runner_policy::tests::fixture_root;

#[test]
fn alias_copy_budget_accounts_for_scalar_bytes_before_materializing() {
    let root = fixture_root();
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
    use crate::runner_policy::matrix::{resolve_runs_on, RunsOn};

    let root = fixture_root();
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
    use crate::runner_policy::matrix::{resolve_runs_on, RunsOn};
    use std::collections::BTreeSet;

    let root = fixture_root();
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
            matches!(resolve(name), RunsOn::LiteralWithUncertainty { label, reason, membership_known: true }
            if label == "fleet-small" && reason.contains(expected)),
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
            matches!(resolve(name), RunsOn::LiteralWithUncertainty { label, reason, membership_known: false }
            if label == "fleet-small" && reason.contains(expected)),
            "{name}"
        );
    }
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

#[test]
fn quoted_merge_like_key_preserves_sibling_runner_while_plain_merge_stays_uncertain() {
    use crate::runner_policy::matrix::{resolve_runs_on, RunsOn};
    use std::collections::BTreeSet;

    let yaml = r#"
jobs:
  quoted:
    runs-on: ${{ matrix.target.runner }}
    strategy:
      matrix:
        target:
          - "<<": literal
            runner: fleet-denied
  str_tagged:
    runs-on: ${{ matrix.target.runner }}
    strategy:
      matrix:
        target:
          - !!str <<: literal
            runner: fleet-denied
  quoted_include_and_exclude:
    runs-on: ${{ matrix.target.runner }}
    strategy:
      matrix:
        target:
          - "<<": literal
            runner: fleet-denied
        exclude:
          - target: { "<<": other }
        include:
          - "<<": literal
            extra: 1
  plain:
    runs-on: ${{ matrix.target.runner }}
    strategy:
      matrix:
        target:
          - <<: { extra: 1 }
            runner: fleet-denied
  merge_tagged:
    runs-on: fleet${{ matrix.target.suffix }}
    strategy:
      matrix:
        target:
          - !!merge <<: { suffix: -gpu }
  verbatim_merge_tagged:
    runs-on: fleet${{ matrix.target.suffix }}
    strategy:
      matrix:
        target:
          - !<tag:yaml.org,2002:merge> <<: { suffix: -gpu }
"#;
    let doc = Document::parse_single_with_scalars(yaml).ok().unwrap();
    let jobs = doc.field(doc.roots()[0], "jobs").unwrap();
    let resolve = |name| {
        let job = doc.field(jobs, name).unwrap();
        let runner = doc.field(job, "runs-on").unwrap();
        let RunnerValues::Projected(projected, runs_on) = runner_values(&doc, job, runner).unwrap()
        else {
            panic!("expected projected runner values for {name}");
        };
        resolve_runs_on(&projected, &runs_on)
    };
    for literal in ["quoted", "str_tagged", "quoted_include_and_exclude"] {
        assert!(
            matches!(
                resolve(literal),
                RunsOn::Labels(labels) if labels == BTreeSet::from(["fleet-denied".to_owned()])
            ),
            "{literal}"
        );
    }
    for merged in ["plain", "merge_tagged", "verbatim_merge_tagged"] {
        assert!(
            matches!(
                resolve(merged),
                RunsOn::Unanalyzable(reason) if reason.contains("cannot be resolved statically")
            ),
            "{merged}"
        );
    }
}
