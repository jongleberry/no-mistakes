use super::*;
use crate::codebase::rules::github_actions_runner_policy::RULE_ID;
use crate::codebase::ts_source::FileInventory;
use no_mistakes_rules_actions::runner_policy::options::{compile, Options};
use std::collections::BTreeMap;
use std::sync::Arc;

#[test]
fn malformed_workflow_shapes_keep_reliable_job_locations() {
    let root = crate::test_support::rule_fixture_root(RULE_ID).join("scan-edges");
    let paths = [
        "broken.yml",
        "sequence.yml",
        "missing-jobs.yml",
        "mixed.yml",
        "scalar-jobs.yml",
        "multi-document.yml",
    ]
    .map(|file| root.join(".github/workflows").join(file));
    let sources = SourceStore::new(Arc::new(FileInventory::from_paths(&paths)));
    let options = compile(Options {
        allowed_labels: Some(vec!["fleet-allowed".into()]),
        ..Options::default()
    })
    .unwrap();
    let scan = |file: &str, policy| {
        let rel = format!(".github/workflows/{file}");
        scan_workflow(&root, &root.join(&rel), &rel, &sources, &options, policy)
    };

    for file in ["invalid-file.yml", "broken.yml", "sequence.yml"] {
        let result = scan(file, Unanalyzable::Advise);
        assert!(result.unresolved_workflow, "{file}");
        assert_eq!(result.diagnostics.advisories.len(), 1, "{file}");
        assert!(result.diagnostics.findings.is_empty(), "{file}");
    }
    for (file, line) in [("scalar-jobs.yml", 2), ("multi-document.yml", 3)] {
        let result = scan(file, Unanalyzable::Report);
        assert!(result.unresolved_workflow, "{file}");
        assert_eq!(result.diagnostics.findings.len(), 1, "{file}");
        assert_eq!(result.diagnostics.findings[0].line, line, "{file}");
    }
    let no_jobs = scan("missing-jobs.yml", Unanalyzable::Report);
    assert!(no_jobs.unresolved_workflow);
    assert_eq!(no_jobs.diagnostics.findings.len(), 1);
    assert!(no_jobs.diagnostics.findings[0]
        .message
        .contains("does not declare `jobs`"));

    let mixed = scan("mixed.yml", Unanalyzable::Advise);
    assert!(mixed.unresolved_workflow);
    assert_eq!(mixed.unresolved_jobs.len(), 3);
    let lines: Vec<_> = mixed
        .diagnostics
        .advisories
        .iter()
        .map(|item| item.line)
        .collect();
    assert_eq!(lines, [1, 4, 5, 7], "{:?}", mixed.diagnostics.advisories);
    assert_eq!(mixed.diagnostics.findings.len(), 1);
    assert_eq!(mixed.diagnostics.findings[0].line, 9);
    assert!(mixed.diagnostics.findings[0]
        .message
        .contains("fleet-denied"));
    assert_eq!(
        mixed.diagnostics.findings[0].target.as_deref(),
        Some("valid")
    );
}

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
fn ambiguous_jobs_and_invalid_calls_follow_unanalyzable_policy() {
    let root = crate::test_support::rule_fixture_root(RULE_ID).join("scan-edges");
    let cases = [
        ("duplicate-jobs.yml", vec![5], None),
        (
            "malformed-job-keys.yml",
            vec![3, 5, 7, 13, 15, 19, 21, 23, 25, 27, 29, 31, 35, 39],
            Some(18),
        ),
        ("unrelated-alias.yml", vec![31], Some(33)),
    ];
    let paths = cases
        .iter()
        .map(|(name, _, _)| root.join(".github/workflows").join(name))
        .collect::<Vec<_>>();
    let sources = SourceStore::new(Arc::new(FileInventory::from_paths(&paths)));
    let opts = compile(Options {
        allowed_labels: Some(vec!["fleet-allowed".into()]),
        ..Options::default()
    })
    .unwrap();
    for (name, advisories, denied_at) in cases {
        let rel = format!(".github/workflows/{name}");
        let result = scan_workflow(
            &root,
            &root.join(&rel),
            &rel,
            &sources,
            &opts,
            Unanalyzable::Advise,
        );
        assert_eq!(
            result
                .diagnostics
                .advisories
                .iter()
                .map(|finding| finding.line)
                .collect::<Vec<_>>(),
            advisories,
            "{name}"
        );
        assert_eq!(
            result
                .diagnostics
                .findings
                .iter()
                .map(|finding| finding.line)
                .collect::<Vec<_>>(),
            denied_at.into_iter().collect::<Vec<_>>(),
            "{name}"
        );
    }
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
fn matrix_projection_limit_keeps_literal_restrictions_without_guessing_membership() {
    use no_mistakes_rules_actions::runner_policy::options::RestrictedLabelPolicy;

    let root = crate::test_support::rule_fixture_root(RULE_ID).join("projection-limit");
    let rel = ".github/workflows/ci.yml";
    let path = root.join(rel);
    let sources = SourceStore::new(Arc::new(FileInventory::from_paths(std::slice::from_ref(
        &path,
    ))));
    let options = compile(Options {
        allowed_labels: Some(vec!["fleet-allowed".into()]),
        required_jobs: BTreeMap::from([("ci.yml:oversized".into(), "fleet-allowed".into())]),
        exact_label_jobs: BTreeMap::from([("fleet-denied".into(), vec!["ci.yml:ample".into()])]),
        restricted_labels: BTreeMap::from([(
            "fleet-denied".into(),
            RestrictedLabelPolicy {
                disallow_services: true,
                ..RestrictedLabelPolicy::default()
            },
        )]),
        ..Options::default()
    })
    .unwrap();
    for mode in [Unanalyzable::Advise, Unanalyzable::Ignore] {
        let result = scan_workflow(&root, &path, rel, &sources, &options, mode);
        assert!(!result.unresolved_workflow);
        assert_eq!(result.unresolved_jobs.len(), 1);
        assert_eq!(result.unresolved_jobs.first().unwrap().job, "oversized");
        assert!(result.matched_required.is_empty());
        assert!(result.label_jobs.is_empty());
        let findings = &result.diagnostics.findings;
        assert_eq!(findings.len(), 4, "{findings:?}");
        assert!(findings
            .iter()
            .all(|finding| finding.target.as_deref() == Some("oversized")));
        assert!(findings.iter().any(
            |finding| finding.message.contains("disallowed runner label")
                && finding.message.contains("fleet-denied")
        ));
        assert!(findings
            .iter()
            .any(|finding| finding.message.contains("services")));
        assert!(findings
            .iter()
            .any(|finding| finding.message.contains("must run on `fleet-allowed`")));
        assert!(findings
            .iter()
            .any(|finding| finding.message.contains("restricted by exactLabelJobs")));
        let advisories = &result.diagnostics.advisories;
        assert_eq!(
            advisories.len(),
            usize::from(matches!(mode, Unanalyzable::Advise))
        );
        if let Some(advisory) = advisories.first() {
            assert!(
                advisory.message.contains("strategy.matrix")
                    && advisory.message.contains("projection limit")
            );
        }
    }
}

#[test]
fn suppressed_exhaustion_report_does_not_block_dropped_known_action() {
    let root = crate::test_support::rule_fixture_root(RULE_ID).join("projection-limit");
    let rel = ".github/workflows/ci.yml";
    let path = root.join(rel);
    let sources = SourceStore::new(Arc::new(FileInventory::from_paths(std::slice::from_ref(
        &path,
    ))));
    let options = compile(Options::default()).unwrap();
    let mut scan = scan_workflow(&root, &path, rel, &sources, &options, Unanalyzable::Ignore);
    scan.restricted_action_budget.exhaust();
    scan.report_restricted_action_budget(rel, Unanalyzable::Ignore);
    assert!(scan.diagnostics.findings.is_empty());

    scan.restricted_action_budget.drop_known_action();
    scan.report_restricted_action_budget(rel, Unanalyzable::Ignore);
    scan.report_restricted_action_budget(rel, Unanalyzable::Ignore);
    assert_eq!(scan.diagnostics.findings.len(), 1);
    assert!(scan.diagnostics.findings[0].message.contains("omitted"));
}
