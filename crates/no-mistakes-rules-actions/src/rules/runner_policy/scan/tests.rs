use super::super::super::tests::{rule_fixture_root, TestActionsHost, TestConfig};
use super::super::RULE_ID;
use super::*;
use crate::runner_policy::{
    options::{compile, Options},
    scan::finding,
};

#[test]
fn repeated_policy_applications_keep_known_matrix_violations() {
    let root = rule_fixture_root(RULE_ID).join("scan-edges");
    let rel = ".github/workflows/boolean-and-partial.yml";
    let path = root.join(rel);
    let cfg = TestConfig::default();
    let host = TestActionsHost::new(&root, &cfg);
    let options = compile(Options {
        allowed_labels: Some(vec!["fleet-allowed".into()]),
        ..Options::default()
    })
    .unwrap();
    for policy in [Unanalyzable::Advise, Unanalyzable::Ignore] {
        let scanned = scan_workflow_with_message(&host, &path, rel, &options, policy, None);
        let findings: Vec<_> = scanned
            .diagnostics
            .findings
            .iter()
            .map(|f| (f.target.as_deref(), f.line))
            .collect();
        assert_eq!(findings, [(Some("true"), 5), (Some("partial"), 12)]);
        assert_eq!(
            scanned.diagnostics.advisories.len(),
            usize::from(matches!(policy, Unanalyzable::Advise))
        );
        assert_eq!(scanned.unresolved_jobs.len(), 1);
    }
    assert_eq!(host.physical_read_count(), 1);
}

#[test]
fn suppression_classification_is_invoked_by_runner_scanner() {
    let root = rule_fixture_root(RULE_ID).join("action-budget");
    let rel = ".github/workflows/action-budget-step-suppression.yml";
    let cfg = TestConfig::default();
    let host = TestActionsHost::new(&root, &cfg);
    let candidate = finding(rel, 7, "build", "suppressed action".into());
    assert!(host.classify_suppression(&candidate, false).is_some());
}
