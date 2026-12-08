use super::*;
use crate::codebase::ts_source::FileInventory;
use std::sync::Arc;

#[test]
fn borrowed_permissions_entrypoint_agrees_with_shared_sources() {
    let root = crate::test_support::rule_fixture_root(RULE_ID)
        .join("main")
        .canonicalize()
        .unwrap();
    let paths =
        ["publish.yml", "release.yml"].map(|file| root.join(".github/workflows").join(file));
    let config = serde_yaml::from_str(
        "
rules:
  - rule: github-actions-reusable-workflow-permissions
    scope: repository
",
    )
    .unwrap();
    let inventory = Arc::new(FileInventory::from_paths(&paths));
    let sources = SourceStore::new(inventory);
    let borrowed = check_with_files(&root, &config, &paths).unwrap();
    let shared = check_with_files_and_sources(&root, &config, &paths, &sources, false).unwrap();
    assert!(borrowed
        .iter()
        .any(|finding| finding.message.contains("without granting")));
    assert_eq!(borrowed, shared);
}

#[test]
fn unavailable_workflows_keep_permissions_advisories_and_custom_messages() {
    let root = crate::test_support::rule_fixture_root(RULE_ID)
        .join("source-shapes")
        .canonicalize()
        .unwrap();
    let paths = ["caller.yml", "broken.yml", "jobless.yml", "unavailable.yml"]
        .map(|file| root.join(".github/workflows").join(file));
    let config = serde_yaml::from_str(
        "
rules:
  - rule: github-actions-reusable-workflow-permissions
    scope: repository
    message: workflow permissions could not be compared
    options:
      unanalyzable: advise
",
    )
    .unwrap();
    let inventory = Arc::new(FileInventory::from_paths(&paths));
    let sources = SourceStore::new(inventory);
    let report =
        diagnostics_with_files_and_sources(&root, &config, &paths, &sources, false).unwrap();
    assert!(report.findings.is_empty());
    let targets = report
        .advisories
        .iter()
        .map(|finding| (finding.file.as_str(), finding.line))
        .collect::<Vec<_>>();
    assert_eq!(
        targets,
        [
            (".github/workflows/broken.yml", 1),
            (".github/workflows/caller.yml", 5),
            (".github/workflows/unavailable.yml", 1),
        ]
    );
    assert!(report
        .advisories
        .iter()
        .all(|finding| finding.message == "workflow permissions could not be compared"));
}

#[cfg(unix)]
#[test]
fn shared_permissions_loader_rejects_outside_and_missing_workflows() {
    let fixture =
        crate::test_support::rule_fixture_root("github-actions-runner-policy").join("symlink-root");
    let root = fixture.canonicalize().unwrap();
    let outside = root.join(".github/workflows/outside.yml");
    let missing = root.join(".github/workflows/missing.yml");
    let inside = root.join(".github/workflows/inside.yml");
    let sources = SourceStore::new(Arc::new(FileInventory::from_paths(&[
        outside.clone(),
        missing.clone(),
        inside.clone(),
    ])));
    sources.guard_workflows([outside.clone(), missing.clone(), inside.clone()]);
    assert!(read_permissions_workflow(&root, &outside, &sources).is_err());
    assert!(read_permissions_workflow(&root, &missing, &sources).is_err());
    assert_eq!(sources.physical_read_count(), 0);
    assert!(read_permissions_workflow(&root, &inside, &sources).is_ok());
    assert_eq!(sources.physical_read_count(), 1);
}

#[cfg(unix)]
#[test]
fn permissions_containment_follows_each_loaded_workflow() {
    let root = crate::test_support::rule_fixture_root("github-actions-runner-policy")
        .join("symlink-root")
        .canonicalize()
        .unwrap();
    let paths = ["local.yml", "outside.yml", "caller.yml"]
        .map(|file| root.join(".github/workflows").join(file));
    for (selected_workflow, expected_findings) in [("local.yml", 1), ("outside.yml", 2)] {
        let config = serde_yaml::from_str(&format!(
            "
rules:
  - rule: github-actions-reusable-workflow-permissions
    scope: repository
    options:
      unanalyzable: report
  - rule: github-actions-runner-policy
    scope: repository
    include: ['.github/workflows/{selected_workflow}']
    options:
      allowedLabels: [fleet]
",
        ))
        .unwrap();
        let findings = check_with_files(&root, &config, &paths).unwrap();
        assert_eq!(findings.len(), expected_findings, "{findings:?}");
        assert_eq!(findings[0].file, ".github/workflows/caller.yml");
        if expected_findings == 1 {
            assert!(findings[0]
                .message
                .contains("does not declare workflow_call"));
        } else {
            assert!(
                findings[0]
                    .message
                    .contains("local workflow resolves outside the checkout"),
                "{}",
                findings[0].message
            );
            assert!(
                findings[0].message.contains("inside the checkout"),
                "{}",
                findings[0].message
            );
            assert_eq!(findings[1].file, ".github/workflows/outside.yml");
            assert!(findings[1]
                .message
                .contains("workflow resolves outside the checkout"));
        }
    }
}

#[test]
fn overlapping_runner_policy_and_permissions_share_one_yaml_parse_and_preserve_diagnostics() {
    let root = crate::test_support::rule_fixture_root(RULE_ID)
        .join("main")
        .canonicalize()
        .unwrap();
    let paths = [
        "publish.yml",
        "release.yml",
        "read.yml",
        "implicit.yml",
        "not-callable.yml",
        "invalid-callee.yml",
        "callee-job-sequence.yml",
        "callee-job-scalar.yml",
        "defaults.yml",
    ]
    .map(|file| root.join(".github/workflows").join(file));
    let permissions_only: NoMistakesConfig = serde_yaml::from_str(
        "
rules:
  - rule: github-actions-reusable-workflow-permissions
    scope: repository
    include: [.github/workflows/publish.yml, .github/workflows/defaults.yml]
    options:
      unanalyzable: advise
",
    )
    .unwrap();
    let combined: NoMistakesConfig = serde_yaml::from_str(
        "
rules:
  - rule: github-actions-reusable-workflow-permissions
    scope: repository
    include: [.github/workflows/publish.yml, .github/workflows/defaults.yml]
    options:
      unanalyzable: advise
  - rule: github-actions-runner-policy
    scope: repository
    options:
      unanalyzable: advise
      allowedLabels: [ubuntu-latest]
",
    )
    .unwrap();

    let only_sources = SourceStore::new(Arc::new(FileInventory::from_paths(&paths)));
    let only_diag =
        diagnostics_with_files_and_sources(&root, &permissions_only, &paths, &only_sources, false)
            .unwrap();
    assert_eq!(only_sources.yaml_parse_count(), paths.len());
    assert_eq!(only_sources.workflow_root_resolution_count(), 0);

    let combined_sources = SourceStore::new(Arc::new(FileInventory::from_paths(&paths)));
    let _runner_diag = super::super::github_actions_runner_policy::diagnostics_with_files_and_sources(
        &root,
        &combined,
        &paths,
        &combined_sources,
        false,
    )
    .unwrap();
    let combined_diag =
        diagnostics_with_files_and_sources(&root, &combined, &paths, &combined_sources, false)
            .unwrap();

    assert_eq!(combined_diag.findings, only_diag.findings);
    assert_eq!(combined_diag.advisories, only_diag.advisories);
    assert_eq!(
        combined_sources.yaml_parse_count(),
        paths.len(),
        "overlapping runner-policy and reusable-workflow-permissions must parse each workflow once"
    );
    assert_eq!(combined_sources.workflow_root_resolution_count(), 1);
    assert_eq!(combined_sources.workflow_path_resolution_count(), paths.len());

    let broken = [root.join(".github/workflows/invalid-callee.yml")];
    let broken_config: NoMistakesConfig = serde_yaml::from_str(
        "
rules:
  - rule: github-actions-reusable-workflow-permissions
    scope: repository
    options:
      unanalyzable: advise
  - rule: github-actions-runner-policy
    scope: repository
    options:
      unanalyzable: advise
      allowedLabels: [ubuntu-latest]
",
    )
    .unwrap();
    let broken_sources = SourceStore::new(Arc::new(FileInventory::from_paths(&broken)));
    let _ = super::super::github_actions_runner_policy::diagnostics_with_files_and_sources(
        &root,
        &broken_config,
        &broken,
        &broken_sources,
        false,
    )
    .unwrap();
    let broken_diag =
        diagnostics_with_files_and_sources(&root, &broken_config, &broken, &broken_sources, false)
            .unwrap();
    assert!(broken_diag.findings.is_empty());
    assert_eq!(broken_diag.advisories.len(), 1);
    assert_eq!(broken_diag.advisories[0].rule, RULE_ID);
    assert_eq!(
        broken_diag.advisories[0].target.as_deref(),
        Some("unanalyzable")
    );
    assert_eq!(broken_sources.yaml_parse_count(), 1);
}

#[test]
fn shared_parse_rejects_duplicate_keys_and_preserves_syntax_error_line_suppressions() {
    let root = crate::test_support::rule_fixture_root(RULE_ID)
        .join("shared-parse-edges")
        .canonicalize()
        .unwrap();
    let paths = [
        "valid-callee.yml",
        "dup-callee.yml",
        "caller-of-dup.yml",
        "dup-caller.yml",
        "suppressed-syntax.yml",
        "unsuppressed-syntax.yml",
    ]
    .map(|file| root.join(".github/workflows").join(file));
    let permissions_only: NoMistakesConfig = serde_yaml::from_str(
        "
rules:
  - rule: github-actions-reusable-workflow-permissions
    scope: repository
    options:
      unanalyzable: report
",
    )
    .unwrap();
    let combined: NoMistakesConfig = serde_yaml::from_str(
        "
rules:
  - rule: github-actions-reusable-workflow-permissions
    scope: repository
    options:
      unanalyzable: report
  - rule: github-actions-runner-policy
    scope: repository
    options:
      unanalyzable: report
      allowedLabels: [fleet]
",
    )
    .unwrap();

    let only_sources = SourceStore::new(Arc::new(FileInventory::from_paths(&paths)));
    let only_diag =
        diagnostics_with_files_and_sources(&root, &permissions_only, &paths, &only_sources, false)
            .unwrap();

    let combined_sources = SourceStore::new(Arc::new(FileInventory::from_paths(&paths)));
    let _ = super::super::github_actions_runner_policy::diagnostics_with_files_and_sources(
        &root,
        &combined,
        &paths,
        &combined_sources,
        false,
    )
    .unwrap();
    let combined_diag =
        diagnostics_with_files_and_sources(&root, &combined, &paths, &combined_sources, false)
            .unwrap();

    fn summary(diag: &AnalysisDiagnostics) -> Vec<(&str, usize, Option<&str>)> {
        diag.findings
            .iter()
            .map(|f| (f.file.as_str(), f.line, f.target.as_deref()))
            .collect()
    }
    let expected = vec![
        (".github/workflows/caller-of-dup.yml", 6, Some("call")),
        (".github/workflows/dup-callee.yml", 8, Some("unanalyzable")),
        (".github/workflows/dup-caller.yml", 4, Some("unanalyzable")),
        (
            ".github/workflows/unsuppressed-syntax.yml",
            4,
            Some("unanalyzable"),
        ),
    ];
    assert_eq!(summary(&only_diag), expected, "{:?}", only_diag.findings);
    assert_eq!(
        summary(&combined_diag),
        expected,
        "{:?}",
        combined_diag.findings
    );
    assert!(combined_diag.findings[0]
        .message
        .contains("local workflow YAML could not be parsed"));
    assert_eq!(combined_sources.yaml_parse_count(), paths.len());
}
