use super::super::tests::{rule_fixture_root, TestActionsHost, TestConfig};
use super::*;

#[test]
fn diagnostics_report_permissions_gaps_and_custom_messages() {
    let root = rule_fixture_root(RULE_ID)
        .join("main")
        .canonicalize()
        .unwrap();
    let paths =
        ["publish.yml", "release.yml"].map(|file| root.join(".github/workflows").join(file));
    let config: TestConfig = serde_yaml::from_str(
        "rules:\n  - rule: github-actions-reusable-workflow-permissions\n    scope: repository\n",
    )
    .unwrap();
    let host = TestActionsHost::new(&root, &config);
    let diag = diagnostics_with_files_and_sources(&host, &paths, false).unwrap();
    assert!(diag
        .findings
        .iter()
        .any(|finding| finding.message.contains("without granting")));

    let root = rule_fixture_root(RULE_ID)
        .join("source-shapes")
        .canonicalize()
        .unwrap();
    let paths = ["caller.yml", "broken.yml", "jobless.yml", "unavailable.yml"]
        .map(|file| root.join(".github/workflows").join(file));
    let config: TestConfig = serde_yaml::from_str(
        "rules:\n  - rule: github-actions-reusable-workflow-permissions\n    scope: repository\n    message: workflow permissions could not be compared\n    options:\n      unanalyzable: advise\n",
    )
    .unwrap();
    let host = TestActionsHost::new(&root, &config);
    let report = diagnostics_with_files_and_sources(&host, &paths, false).unwrap();
    assert!(report.findings.is_empty());
    let targets: Vec<_> = report
        .advisories
        .iter()
        .map(|finding| (finding.file.as_str(), finding.line))
        .collect();
    assert_eq!(
        targets,
        [
            (".github/workflows/broken.yml", 1),
            (".github/workflows/caller.yml", 5),
            (".github/workflows/unavailable.yml", 1),
        ]
    );
    assert!(report.advisories.iter().all(|finding| finding
        .message
        .starts_with("workflow permissions could not be compared: ")));
}

#[cfg(unix)]
#[test]
fn shared_permissions_loader_rejects_outside_and_missing_workflows() {
    let root = rule_fixture_root("github-actions-runner-policy")
        .join("symlink-root")
        .canonicalize()
        .unwrap();
    let outside = root.join(".github/workflows/outside.yml");
    let missing = root.join(".github/workflows/missing.yml");
    let inside = root.join(".github/workflows/inside.yml");
    let cfg = TestConfig::default();
    let host = TestActionsHost::new(&root, &cfg);
    host.guard_workflows(vec![outside.clone(), missing.clone(), inside.clone()]);
    assert!(read_permissions_workflow(&host, &outside).is_err());
    assert!(read_permissions_workflow(&host, &missing).is_err());
    assert_eq!(host.physical_read_count(), 0);
    assert!(read_permissions_workflow(&host, &inside).is_ok());
    assert_eq!(host.physical_read_count(), 1);
}

#[cfg(unix)]
#[test]
fn permissions_containment_follows_each_loaded_workflow() {
    let root = rule_fixture_root("github-actions-runner-policy")
        .join("symlink-root")
        .canonicalize()
        .unwrap();
    let paths = ["local.yml", "outside.yml", "caller.yml"]
        .map(|file| root.join(".github/workflows").join(file));
    for (selected_workflow, expected_findings) in [("local.yml", 1), ("outside.yml", 2)] {
        let config: TestConfig = serde_yaml::from_str(&format!(
            "rules:\n  - rule: github-actions-reusable-workflow-permissions\n    scope: repository\n    options:\n      unanalyzable: report\n  - rule: github-actions-runner-policy\n    scope: repository\n    include: ['.github/workflows/{selected_workflow}']\n    options:\n      allowedLabels: [fleet]\n"
        ))
        .unwrap();
        let host = TestActionsHost::new(&root, &config);
        let findings = diagnostics_with_files_and_sources(&host, &paths, false)
            .unwrap()
            .findings;
        assert_eq!(findings.len(), expected_findings, "{findings:?}");
        assert_eq!(findings[0].file, ".github/workflows/caller.yml");
        if expected_findings == 1 {
            assert!(findings[0]
                .message
                .contains("does not declare workflow_call"));
        } else {
            assert!(findings[0]
                .message
                .contains("local workflow resolves outside the checkout"));
            assert!(findings[0].message.contains("inside the checkout"));
            assert_eq!(findings[1].file, ".github/workflows/outside.yml");
            assert!(findings[1]
                .message
                .contains("workflow resolves outside the checkout"));
        }
    }
}

#[test]
fn shared_parse_rejects_duplicate_keys_and_preserves_syntax_error_line_suppressions() {
    let root = rule_fixture_root(RULE_ID)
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
    let combined: TestConfig = serde_yaml::from_str(
        "rules:\n  - rule: github-actions-reusable-workflow-permissions\n    scope: repository\n    options:\n      unanalyzable: report\n  - rule: github-actions-runner-policy\n    scope: repository\n    options:\n      unanalyzable: report\n      allowedLabels: [fleet]\n",
    )
    .unwrap();
    let host = TestActionsHost::new(&root, &combined);
    let combined_diag = diagnostics_with_files_and_sources(&host, &paths, false).unwrap();
    let summary: Vec<_> = combined_diag
        .findings
        .iter()
        .map(|f| (f.file.as_str(), f.line, f.target.as_deref()))
        .collect();
    assert_eq!(
        summary,
        vec![
            (".github/workflows/caller-of-dup.yml", 6, Some("call")),
            (".github/workflows/dup-callee.yml", 8, Some("unanalyzable")),
            (".github/workflows/dup-caller.yml", 4, Some("unanalyzable")),
            (
                ".github/workflows/unsuppressed-syntax.yml",
                4,
                Some("unanalyzable"),
            ),
        ],
        "{:?}",
        combined_diag.findings
    );
    assert!(combined_diag.findings[0]
        .message
        .contains("local workflow YAML could not be parsed"));
}
