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
    assert_eq!(value(&doc, short, 0, &mut remaining), Some(Value::String("tiny".into())));
    assert_eq!(remaining, 28);
    let mut remaining = budget;
    assert!(value(&doc, long, 0, &mut remaining).is_none());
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
        runner_values(&doc, job, runner)
    };
    for name in ["direct-array", "labels-array", "labels-expression"] {
        let (job, runner) = project(name).unwrap();
        assert!(matches!(resolve_runs_on(&job, &runner), RunsOn::Array), "{name}");
    }
    for (name, reason) in [
        ("group-only", "uses a mapping"),
        ("missing-strategy", "missing or not a static mapping"),
        ("missing-matrix", "missing or not a static mapping"),
        ("merged-strategy", "uses a YAML merge key"),
    ] {
        let (job, runner) = project(name).unwrap();
        assert!(matches!(resolve_runs_on(&job, &runner), RunsOn::Unanalyzable(detail) if detail.contains(reason)), "{name}");
    }
    let (job, runner) = project("matrix-with-scalar-values").unwrap();
    let RunsOn::Labels(labels) = resolve_runs_on(&job, &runner) else {
        panic!("expected static runner labels");
    };
    assert_eq!(labels.into_iter().collect::<Vec<_>>(), ["fleet-1.5false", "fleet-1.5true"]);
    for name in ["duplicate-axis", "linked-cycle"] {
        assert!(project(name).is_err(), "{name}");
    }
    for (name, reason) in [
        ("repeated-matrix-field", "`strategy` repeats the `matrix` key"),
        ("repeated-labels-field", "`runs-on` repeats the `labels` key"),
    ] {
        assert_eq!(project(name).unwrap_err(), reason);
    }
}
