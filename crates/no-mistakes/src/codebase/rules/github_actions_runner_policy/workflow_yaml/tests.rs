use super::super::RULE_ID;
use super::load;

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
    use super::super::scan::scan_workflow;
    use crate::codebase::ts_source::{FileInventory, SourceStore};
    use crate::config::v2::Unanalyzable;
    use no_mistakes_rules_actions::runner_policy::options::{compile, Options};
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
fn guard_selected_workflows_skips_invalid_applications_and_guards_valid_ones() {
    use super::super::guard_selected_workflows;
    use crate::codebase::ts_source::{FileInventory, SourceStore};
    use crate::config::v2::NoMistakesConfig;
    use std::sync::Arc;

    let root = crate::test_support::rule_fixture_root(RULE_ID).join("main");
    let ci = root.join(".github/workflows/ci.yml");
    let nightly = root.join(".github/workflows/nightly.yml");
    let files = [ci.clone(), nightly.clone()];
    let sources = SourceStore::new(Arc::new(FileInventory::from_paths(&files)));
    let config: NoMistakesConfig = serde_yaml::from_str(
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
    guard_selected_workflows(&root, &config, &files, &sources);
    assert!(sources.workflow_is_guarded(&ci));
    assert!(!sources.workflow_is_guarded(&nightly));
}
