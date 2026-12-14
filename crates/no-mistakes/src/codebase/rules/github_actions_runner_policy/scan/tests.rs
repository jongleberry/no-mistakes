use super::*;
use crate::codebase::rules::github_actions_runner_policy::RULE_ID;
use crate::codebase::ts_source::FileInventory;
use no_mistakes_rules_actions::runner_policy::{
    options::{compile, Options},
    scan::finding,
};
use std::sync::Arc;

#[test]
fn repeated_policy_applications_share_positions_and_keep_known_matrix_violations() {
    let root = crate::test_support::rule_fixture_root(RULE_ID).join("scan-edges");
    let rel = ".github/workflows/boolean-and-partial.yml";
    let path = root.join(rel);
    let sources = SourceStore::new(Arc::new(FileInventory::from_paths(std::slice::from_ref(
        &path,
    ))));
    let options = compile(Options {
        allowed_labels: Some(vec!["fleet-allowed".into()]),
        ..Options::default()
    })
    .unwrap();
    for policy in [Unanalyzable::Advise, Unanalyzable::Ignore] {
        let scanned = scan_workflow(&root, &path, rel, &sources, &options, policy);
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
    assert_eq!(sources.physical_read_count(), 1);
    assert_eq!(sources.yaml_parse_count(), 1);
}

#[test]
fn runner_and_reusable_permissions_share_one_positional_workflow_parse() {
    use crate::codebase::rules::{
        github_actions_reusable_workflow_permissions, github_actions_runner_policy,
    };
    use crate::config::v2::NoMistakesConfig;
    use crate::diagnostics::InvocationObserver;

    let root = crate::test_support::rule_fixture_root(RULE_ID)
        .join("main")
        .canonicalize()
        .unwrap();
    let files = [root.join(".github/workflows/ci.yml")];
    let observer = InvocationObserver::new(true);
    let inventory = Arc::new(FileInventory::from_paths(&files));
    let sources = SourceStore::new_observed(inventory, Some(Arc::clone(&observer)));
    let config: NoMistakesConfig = serde_yaml::from_str(
        "
rules:
  - rule: github-actions-runner-policy
    scope: repository
  - rule: github-actions-reusable-workflow-permissions
    scope: repository
",
    )
    .unwrap();
    github_actions_runner_policy::diagnostics_with_files_and_sources(
        &root, &config, &files, &sources, true,
    )
    .unwrap();
    let report = github_actions_reusable_workflow_permissions::diagnostics_with_files_and_sources(
        &root, &config, &files, &sources, true,
    )
    .unwrap();
    assert!(report
        .findings
        .iter()
        .any(|finding| finding.message.contains("local workflow was not found")));
    let work = observer.verbose_snapshot().unwrap().work;
    assert_eq!(sources.physical_read_count(), 1);
    assert_eq!(work["yaml.positional_parses"], 1);
    assert_eq!(work["yaml.cache_hits"], 1);
    assert_eq!(work["yaml.parses"], 1);
    let observer = InvocationObserver::new(true);
    let inventory = Arc::new(FileInventory::from_paths(&files));
    let sources = SourceStore::new_observed(inventory, Some(Arc::clone(&observer)));
    let mut permissions_only = config;
    permissions_only.rules.remove(0);
    let lightweight =
        github_actions_reusable_workflow_permissions::diagnostics_with_files_and_sources(
            &root,
            &permissions_only,
            &files,
            &sources,
            true,
        )
        .unwrap();
    assert_eq!(lightweight.findings, report.findings);
    let work = observer.verbose_snapshot().unwrap().work;
    assert!(!work.contains_key("yaml.positional_parses"));
    assert_eq!(work["yaml.parses"], 1);
}

#[test]
fn only_overlapping_workflow_paths_use_the_rich_positional_document() {
    use crate::codebase::rules::github_actions_reusable_workflow_permissions;
    use crate::config::v2::NoMistakesConfig;
    use crate::diagnostics::InvocationObserver;

    let root = crate::test_support::rule_fixture_root(RULE_ID)
        .join("main")
        .canonicalize()
        .unwrap();
    let files = ["ci.yml", "excluded.yml"].map(|name| root.join(".github/workflows").join(name));
    for (exclude_paths, expected) in [
        ("[ .github/workflows/excluded.yml ]", 1),
        ("[ .github/workflows/ci.yml ]", 1),
        (
            "[ .github/workflows/ci.yml, .github/workflows/excluded.yml ]",
            0,
        ),
    ] {
        let observer = InvocationObserver::new(true);
        let inventory = Arc::new(FileInventory::from_paths(&files));
        let sources = SourceStore::new_observed(inventory, Some(Arc::clone(&observer)));
        let config: NoMistakesConfig = serde_yaml::from_str(&format!(
            "
rules:
  - rule: github-actions-runner-policy
    scope: repository
    options:
      excludePaths: {exclude_paths}
  - rule: github-actions-reusable-workflow-permissions
    scope: repository
    include: [ .github/workflows/ci.yml ]
"
        ))
        .unwrap();
        github_actions_reusable_workflow_permissions::diagnostics_with_files_and_sources(
            &root, &config, &files, &sources, true,
        )
        .unwrap();
        let work = observer.verbose_snapshot().unwrap().work;
        assert_eq!(
            work.get("yaml.positional_parses")
                .copied()
                .unwrap_or_default(),
            expected,
            "{exclude_paths}"
        );
        assert_eq!(work["yaml.parses"], 2, "{exclude_paths}");
    }
}

#[test]
fn suppression_classification_is_invoked_by_runner_scanner() {
    let root = crate::test_support::rule_fixture_root(RULE_ID).join("action-budget");
    let rel = ".github/workflows/action-budget-step-suppression.yml";
    let path = root.join(rel);
    let sources = SourceStore::new(Arc::new(FileInventory::from_paths(&[path])));
    let candidate = finding(rel, 7, "build", "suppressed action".into());
    assert!(classify_suppression(&root, &sources, &candidate, false).is_some());
}
