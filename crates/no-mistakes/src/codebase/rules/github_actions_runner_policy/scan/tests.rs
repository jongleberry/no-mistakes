use super::*;
use crate::codebase::rules::github_actions_runner_policy::options::{compile, Options};
use crate::codebase::ts_source::FileInventory;
use std::sync::Arc;

#[test]
fn malformed_workflow_shapes_keep_reliable_job_locations() {
    let root = crate::test_support::rule_fixture_root(RULE_ID).join("scan-edges");
    let paths = ["broken.yml", "sequence.yml", "missing-jobs.yml", "mixed.yml", "scalar-jobs.yml", "multi-document.yml"]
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
    assert!(!no_jobs.unresolved_workflow);
    assert!(no_jobs.diagnostics.findings.is_empty());

    let mixed = scan("mixed.yml", Unanalyzable::Advise);
    assert!(mixed.unresolved_workflow);
    assert_eq!(mixed.unresolved_jobs.len(), 3);
    let lines: Vec<_> = mixed.diagnostics.advisories.iter().map(|item| item.line).collect();
    assert_eq!(lines, [1, 4, 5, 7], "{:?}", mixed.diagnostics.advisories);
    assert_eq!(mixed.diagnostics.findings.len(), 1);
    assert_eq!(mixed.diagnostics.findings[0].line, 9);
    assert!(mixed.diagnostics.findings[0].message.contains("fleet-denied"));
    assert_eq!(mixed.diagnostics.findings[0].target.as_deref(), Some("valid"));
}

#[test]
fn repeated_policy_applications_share_positions_and_keep_known_matrix_violations() {
    let root = crate::test_support::rule_fixture_root(RULE_ID).join("scan-edges");
    let rel = ".github/workflows/boolean-and-partial.yml";
    let path = root.join(rel);
    let sources = SourceStore::new(Arc::new(FileInventory::from_paths(std::slice::from_ref(&path))));
    let options = compile(Options {
        allowed_labels: Some(vec!["fleet-allowed".into()]),
        ..Options::default()
    })
    .unwrap();
    for policy in [Unanalyzable::Advise, Unanalyzable::Ignore] {
        let scanned = scan_workflow(&root, &path, rel, &sources, &options, policy);
        let findings: Vec<_> = scanned.diagnostics.findings
            .iter().map(|f| (f.target.as_deref(), f.line)).collect();
        assert_eq!(findings, [(Some("true"), 5), (Some("partial"), 12)]);
        assert_eq!(scanned.diagnostics.advisories.len(), usize::from(matches!(policy, Unanalyzable::Advise)));
        assert_eq!(scanned.unresolved_jobs.len(), 1);
    }
    assert_eq!(sources.physical_read_count(), 1);
    assert_eq!(sources.yaml_parse_count(), 1);
}
