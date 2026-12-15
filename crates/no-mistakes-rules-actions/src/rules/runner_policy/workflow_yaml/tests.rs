use super::super::super::tests::{rule_fixture_root, TestActionsHost, TestConfig};
use super::super::RULE_ID;
use super::load;
use crate::rules::host::ActionsRuleHost;

#[test]
fn workflow_loader_reports_missing_paths_and_read_errors() {
    let root = rule_fixture_root(RULE_ID);
    let missing = root.join("absent-workflow-test-path");
    let cfg = TestConfig::default();
    for (base, path) in [(&missing, &missing), (&root, &missing), (&root, &root)] {
        let host = TestActionsHost::new(base, &cfg);
        let error = load(&host, path).err().expect("workflow load must fail");
        assert!(error.message.contains("cannot read source"), "{error:?}");
    }
}

#[cfg(unix)]
#[test]
fn workflow_loader_rejects_outside_symlink_before_reading() {
    use super::super::scan::scan_workflow_with_message;
    use crate::runner_policy::options::{compile, Options};
    use no_mistakes_rule_kernel::config::analysis_policy::Unanalyzable;

    let root = rule_fixture_root(RULE_ID).join("symlink-root");
    let outside = root.join(".github/workflows/outside.yml");
    let inside = root.join(".github/workflows/inside.yml");
    let cfg = TestConfig::default();
    let host = TestActionsHost::new(&root, &cfg);
    let err = load(&host, &outside)
        .err()
        .expect("outside symlink must be rejected");
    assert!(err.message.contains("outside the checkout"));
    assert!(!err.message.contains("external-secret"));
    assert_eq!(host.physical_read_count(), 0);
    let opts = compile(Options::default()).unwrap();
    for (policy, findings, advisories) in [
        (Unanalyzable::Report, 1, 0),
        (Unanalyzable::Advise, 0, 1),
        (Unanalyzable::Ignore, 0, 0),
    ] {
        let scan = scan_workflow_with_message(
            &host,
            &outside,
            ".github/workflows/outside.yml",
            &opts,
            policy,
            None,
        );
        assert!(scan.unresolved_workflow);
        assert_eq!(scan.diagnostics.findings.len(), findings);
        assert_eq!(scan.diagnostics.advisories.len(), advisories);
        assert_eq!(host.physical_read_count(), 0);
    }
    assert!(load(&host, &inside).is_ok());
    let opts = compile(Options {
        allowed_labels: Some(vec!["other".into()]),
        ..Options::default()
    })
    .unwrap();
    let scan = scan_workflow_with_message(
        &host,
        &inside,
        ".github/workflows/inside.yml",
        &opts,
        Unanalyzable::Report,
        None,
    );
    assert_eq!(scan.diagnostics.findings.len(), 1);
    assert_eq!(
        scan.diagnostics.findings[0].file,
        ".github/workflows/inside.yml"
    );
    assert_eq!(host.physical_read_count(), 1);
}

#[test]
fn guard_selected_workflows_skips_invalid_applications_and_guards_valid_ones() {
    use super::super::guard_selected_workflows;

    let root = rule_fixture_root(RULE_ID).join("main");
    let ci = root.join(".github/workflows/ci.yml");
    let nightly = root.join(".github/workflows/nightly.yml");
    let files = [ci.clone(), nightly.clone()];
    let config: TestConfig = serde_yaml::from_str(
        r"
rules:
  - rule: github-actions-runner-policy
    scope: repository
    options:
      bogusOption: true
  - rule: github-actions-runner-policy
    scope: repository
    options:
      excludePaths: [.github/workflows/nightly.yml]
",
    )
    .unwrap();
    let host = TestActionsHost::new(&root, &config);
    guard_selected_workflows(&host, &files);
    assert!(host.workflow_is_guarded(&ci));
    assert!(!host.workflow_is_guarded(&nightly));
}
