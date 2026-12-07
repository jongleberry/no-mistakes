use super::{diagnostics_with_files_and_sources, RULE_ID};
use crate::codebase::ts_source::{FileInventory, SourceStore};
use std::sync::Arc;

#[test]
fn upstream_matrix_uncertainty_keeps_definite_policy_violations_under_advise() {
    let root = crate::test_support::rule_fixture_root(RULE_ID)
        .join("matrix")
        .canonicalize()
        .unwrap();
    let files = [
        root.join(".github/workflows/uncertain-exclude.yml"),
        root.join(".github/workflows/uncertain-include.yml"),
    ];
    let sources = SourceStore::new(Arc::new(FileInventory::from_paths(&files)));
    let config = serde_yaml::from_str(
        "rules:\n  - rule: github-actions-runner-policy\n    scope: repository\n    options: { allowedLabels: [fleet-small], unanalyzable: advise }\n",
    ).unwrap();
    let diagnostics = diagnostics_with_files_and_sources(&root, &config, &files, &sources, true).unwrap();
    assert_eq!(diagnostics.findings.len(), 2, "{:?}", diagnostics.findings);
    assert!(diagnostics.findings.iter().any(|finding| finding.message.contains("fleet-large")));
    assert!(diagnostics.findings.iter().any(|finding| finding.message.contains("fleet-medium")));
    assert_eq!(diagnostics.advisories.len(), 2, "{:?}", diagnostics.advisories);
    assert!(diagnostics.advisories.iter().any(|item| item.message.contains("`strategy.matrix.exclude`")));
    assert!(diagnostics.advisories.iter().any(|item| item.message.contains("`strategy.matrix.include`")));
}

#[test]
fn runner_policy_keeps_definite_labels_when_matrix_analysis_is_incomplete() {
    let root = crate::test_support::rule_fixture_root(RULE_ID)
        .join("matrix-membership-review")
        .canonicalize()
        .unwrap();
    let exclusion_cases = ["exclude-limit.yml", "exclude-limit-static.yml"];
    let files = [exclusion_cases[0], exclusion_cases[1], "dynamic-membership.yml"]
        .map(|file| root.join(".github/workflows").join(file));
    let sources = SourceStore::new(Arc::new(FileInventory::from_paths(&files)));
    for mode in ["advise", "ignore"] {
        let config = serde_yaml::from_str(&format!(r#"
rules:
  - rule: github-actions-runner-policy
    scope: repository
    options:
      unanalyzable: {mode}
      allowedLabels: [fleet-allowed]
      requiredJobs:
        dynamic-membership.yml:dynamic: fleet-allowed
      exactLabelJobs:
        fleet-dynamic: []
      restrictedLabels:
        fleet-dynamic: {{ disallowServices: true }}
"#)).unwrap();
        let report = diagnostics_with_files_and_sources(&root, &config, &files, &sources, false).unwrap();
        assert_eq!(report.findings.len(), 8, "{mode}: {:?}", report.findings);
        for file in exclusion_cases {
            assert!(report.findings.iter().any(|item| {
                item.file.rsplit('/').next() == Some(file)
                    && item.message.contains("disallowed runner label `fleet-denied`")
            }), "{mode}: {file}");
        }
        assert!(report.findings.iter().any(|item| {
            item.target.as_deref() == Some("verify-object")
                && item.message.contains("disallowed runner label `fleet-denied`")
        }), "{mode}: {:?}", report.findings);
        assert!(report.findings.iter().any(|item| {
            item.target.as_deref() == Some("verify-incompatible-suffix")
                && item.message.contains("disallowed runner label `fleet-denied`")
        }), "{mode}: {:?}", report.findings);
        assert!(report.findings.iter().any(|item| item.message.contains("disallowed runner label `fleet-dynamic`")));
        assert!(report.findings.iter().any(|item| item.message.contains("must not declare `services`")));
        assert_eq!(report.advisories.len(), 5 * usize::from(mode == "advise"));
        if mode == "advise" {
            assert!(report.advisories.iter().any(|item| item.message.contains("static comparison work limit")));
            assert!(report.advisories.iter().any(|item| item.message.contains("missing or not a static mapping")));
        }
    }
}

#[test]
fn dynamic_include_keeps_runners_anchored_in_original_axes() {
    let root = crate::test_support::rule_fixture_root(RULE_ID)
        .join("matrix-membership-review")
        .canonicalize()
        .unwrap();
    let files = [root.join(".github/workflows/dynamic-include.yml")];
    let sources = SourceStore::new(Arc::new(FileInventory::from_paths(&files)));
    let config = serde_yaml::from_str(r"
rules:
  - rule: github-actions-runner-policy
    scope: repository
    options:
      unanalyzable: advise
      allowedLabels: [fleet-allowed]
").unwrap();
    let report = diagnostics_with_files_and_sources(&root, &config, &files, &sources, false).unwrap();
    assert_eq!(report.findings.len(), 1, "{:?}", report.findings);
    assert!(report.findings[0].message.contains("disallowed runner label `fleet-denied`"));
    assert_eq!(report.advisories.len(), 2);
    assert!(report.advisories.iter().all(|item| item.message.contains("include")));
}

#[test]
fn unknown_literal_membership_checks_wrong_assignments_without_counting_jobs() {
    let root = crate::test_support::rule_fixture_root(RULE_ID)
        .join("matrix-membership-review")
        .canonicalize()
        .unwrap();
    let files = [root.join(".github/workflows/dynamic-assignment.yml")];
    let sources = SourceStore::new(Arc::new(FileInventory::from_paths(&files)));
    for mode in ["advise", "ignore"] {
        let config = serde_yaml::from_str(&format!(r"
rules:
  - rule: github-actions-runner-policy
    scope: repository
    options:
      unanalyzable: {mode}
      requiredJobs:
        dynamic-assignment.yml:dynamic: fleet-allowed
        dynamic-assignment.yml:expected: fleet-dynamic
      exactLabelJobs:
        Fleet-Dynamic: [dynamic-assignment.yml:expected, dynamic-assignment.yml:mismatch]
")).unwrap();
        let report = diagnostics_with_files_and_sources(&root, &config, &files, &sources, false).unwrap();
        assert_eq!(report.findings.len(), 3, "{mode}: {:?}", report.findings);
        assert!(report.findings.iter().any(|item| item.message.contains("must run on `fleet-allowed`")));
        assert!(report.findings.iter().any(|item| item.message.contains("restricted by exactLabelJobs")));
        assert!(report.findings.iter().any(|item| item.message.contains("exactLabelJobs expects `dynamic-assignment.yml:mismatch` to run on `Fleet-Dynamic`")));
        assert_eq!(report.advisories.len(), 3 * usize::from(mode == "advise"));
    }
}

#[test]
fn dynamic_matrix_entry_keys_leave_runner_labels_unresolved() {
    let root = crate::test_support::rule_fixture_root(RULE_ID).join("matrix-membership-review");
    let files = [root.join(".github/workflows/dynamic-entry-keys.yml")];
    let sources = SourceStore::new(Arc::new(FileInventory::from_paths(&files)));
    let config = serde_yaml::from_str(r"
rules:
  - rule: github-actions-runner-policy
    scope: repository
    options:
      unanalyzable: advise
      allowedLabels: [fleet-allowed]
").unwrap();
    let report = diagnostics_with_files_and_sources(&root, &config, &files, &sources, false).unwrap();
    assert!(report.findings.is_empty());
    assert_eq!(report.advisories.len(), 2);
    for entry in ["include", "exclude"] {
        let expected = format!("`strategy.matrix.{entry}` uses a dynamic key");
        assert!(report.advisories.iter().any(|item| item.message.contains(&expected)));
    }
}

#[test]
fn expression_keys_do_not_make_nested_exclusions_definitely_miss() {
    let root = crate::test_support::rule_fixture_root(RULE_ID).join("matrix-membership-review");
    let files = [root.join(".github/workflows/nested-exclude-expression-keys.yml")];
    let sources = SourceStore::new(Arc::new(FileInventory::from_paths(&files)));
    for mode in ["advise", "ignore"] {
        let config = serde_yaml::from_str(&format!(r"
rules:
  - rule: github-actions-runner-policy
    scope: repository
    options:
      unanalyzable: {mode}
      allowedLabels: [fleet-allowed]
")).unwrap();
        let report = diagnostics_with_files_and_sources(&root, &config, &files, &sources, false)
            .unwrap();
        assert_eq!(report.findings.len(), 1, "{mode}: {:?}", report.findings);
        assert_eq!(report.findings[0].target.as_deref(), Some("independent-mismatch"));
        assert_eq!(report.advisories.len(), 2 * usize::from(mode == "advise"));
        assert!(report.advisories.iter().all(|finding| finding.message.contains("dynamic matrix key")));
    }
}

#[test]
fn quoted_scalar_keys_in_dynamic_exclusions_stay_uncertain_without_false_violation() {
    let root = crate::test_support::rule_fixture_root(RULE_ID).join("matrix-membership-review");
    let files = [root.join(".github/workflows/nested-exclude-quoted-keys.yml")];
    let sources = SourceStore::new(Arc::new(FileInventory::from_paths(&files)));
    for mode in ["advise", "ignore"] {
        let config = serde_yaml::from_str(&format!(
            "rules:\n  - rule: github-actions-runner-policy\n    scope: repository\n    options:\n      unanalyzable: {mode}\n      allowedLabels: [fleet-allowed]\n"
        ))
        .unwrap();
        let report =
            diagnostics_with_files_and_sources(&root, &config, &files, &sources, false).unwrap();
        assert!(report.findings.is_empty(), "{mode}: {:?}", report.findings);
        assert_eq!(report.advisories.len(), usize::from(mode == "advise"));
    }
}
