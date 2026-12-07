use super::scan::scan_workflow;
use super::{check, diagnostics_with_files_and_sources, RULE_ID};
use crate::codebase::ts_source::{FileInventory, SourceStore};
use crate::codebase::yaml_document::Document;
use crate::config::v2::{NoMistakesConfig, Unanalyzable};
use no_mistakes_rules_actions::runner_policy::{
    locations::WorkflowLocations,
    options::{compile, Options, RestrictedLabelPolicy},
};
use std::collections::BTreeMap;
use std::sync::Arc;

#[test]
fn suppression_tracks_each_aliased_step_and_list_occurrence() {
    let root = crate::test_support::rule_fixture_root(RULE_ID).join("aliases");
    let path = root.join(".github/workflows/ci.yml");
    let source = std::fs::read_to_string(path).unwrap();
    let doc = Document::parse_with_scalars(&source).unwrap();
    let locations = WorkflowLocations::from_document(&doc);
    assert!(locations.jobs_line > 1);
    let config: NoMistakesConfig = serde_yaml::from_str(
        r#"
rules:
  - rule: github-actions-runner-policy
    scope: repository
    options:
      restrictedLabels:
        fleet:
          disallowedActionPrefixes: ["docker://"]
"#,
    )
    .unwrap();
    let findings = check(&root, &config).unwrap();
    let lines: Vec<_> = findings.iter().map(|finding| finding.line).collect();
    assert_eq!(lines, [8, 13, 21, 25], "{findings:?}");
}

#[test]
fn whole_job_alias_reports_and_suppresses_at_each_occurrence() {
    let root = crate::test_support::rule_fixture_root(RULE_ID).join("job-aliases");
    let config: NoMistakesConfig = serde_yaml::from_str(
        r#"
rules:
  - rule: github-actions-runner-policy
    scope: repository
    options:
      allowedLabels: [fleet]
      restrictedLabels:
        fleet-old:
          disallowServices: true
          disallowedActionPrefixes: ["fixture-owner/"]
"#,
    )
    .unwrap();
    let findings = check(&root, &config).unwrap();
    let lines: Vec<_> = findings.iter().map(|finding| finding.line).collect();
    assert_eq!(lines, [9, 9, 9, 11, 12, 15], "{findings:?}");
}

#[test]
fn multiline_job_alias_findings_use_the_alias_line() {
    let root = crate::test_support::rule_fixture_root(RULE_ID).join("job-alias-multiline");
    let config: NoMistakesConfig = serde_yaml::from_str(
        r#"
rules:
  - rule: github-actions-runner-policy
    scope: repository
    options:
      allowedLabels: [fleet]
      restrictedLabels:
        fleet-old:
          disallowServices: true
          disallowedActionPrefixes: ["fixture-owner/"]
"#,
    )
    .unwrap();
    let findings = check(&root, &config).unwrap();
    let lines: Vec<_> = findings.iter().map(|finding| finding.line).collect();
    assert_eq!(lines, [10, 10, 10], "{findings:?}");
}

#[test]
fn suppressed_audit_cap_does_not_hide_later_unicode_action_violation() {
    let root = crate::test_support::rule_fixture_root(RULE_ID).join("action-budget");
    let names = ["audit-cap.yml", "audit-only.yml", "audit-file.yml"];
    let paths = names.map(|name| root.join(".github/workflows").join(name));
    let sources = SourceStore::new(Arc::new(FileInventory::from_paths(&paths)));
    let opts = compile(Options {
        restricted_labels: BTreeMap::from([(
            "fleet".into(),
            RestrictedLabelPolicy {
                disallow_services: false,
                disallowed_action_prefixes: vec!["fixture-owner/".into(), "./.github/actions/équipe".into()],
            },
        )]),
        ..Options::default()
    })
    .unwrap();
    for mode in [Unanalyzable::Report, Unanalyzable::Advise, Unanalyzable::Ignore] {
        for name in names {
            let rel = format!(".github/workflows/{name}");
            let scan = scan_workflow(&root, &root.join(&rel), &rel, &sources, &opts, mode);
            let expected = usize::from(name == "audit-cap.yml");
            assert_eq!(scan.diagnostics.findings.len(), expected, "{name} {mode:?}");
            assert!(scan.diagnostics.advisories.is_empty(), "{name} {mode:?}");
            let retained = if name == "audit-file.yml" { 128 } else { 130 };
            assert_eq!(scan.diagnostics.suppressed.len(), retained, "{name} {mode:?}");
            assert!(scan.diagnostics.suppressed[128..].iter().all(|r| r.reason.contains("detail budget was exhausted")));
            if expected == 1 {
                assert_eq!(scan.diagnostics.findings[0].line, 136);
                assert!(scan.diagnostics.findings[0].message.contains("./.github/actions/Équipe/run"));
            }
        }
    }
}

#[test]
fn action_prefix_case_matching_does_not_split_unicode_scalars() {
    let root = crate::test_support::rule_fixture_root(RULE_ID).join("action-budget");
    let rel = ".github/workflows/unicode-prefix.yml";
    let path = root.join(rel);
    let sources = SourceStore::new(Arc::new(FileInventory::from_paths(std::slice::from_ref(&path))));
    let opts = compile(Options {
        restricted_labels: BTreeMap::from([(
            "fleet".into(),
            RestrictedLabelPolicy {
                disallow_services: false,
                disallowed_action_prefixes: vec!["./.github/actions/équipe".into(), "./.github/actions/i".into()],
            },
        )]),
        ..Options::default()
    })
    .unwrap();
    let scan = scan_workflow(&root, &path, rel, &sources, &opts, Unanalyzable::Report);
    assert_eq!(scan.diagnostics.findings.len(), 1, "{:?}", scan.diagnostics.findings);
    assert_eq!(scan.diagnostics.findings[0].line, 6);
    assert!(scan.diagnostics.findings[0].message.contains("Équipe"));
}

#[test]
fn oversized_custom_message_does_not_expand_compact_suppression_records() {
    let root = crate::test_support::rule_fixture_root(RULE_ID).join("audit-end");
    let mut config: NoMistakesConfig =
        serde_yaml::from_str(&std::fs::read_to_string(root.join("config.yml")).unwrap()).unwrap();
    config.rules[0].message = Some("x".repeat(1_048_577));
    let files = [root.join(".github/workflows/ci.yml")];
    let sources = SourceStore::new(Arc::new(FileInventory::from_paths(&files)));
    let report = diagnostics_with_files_and_sources(&root, &config, &files, &sources, true).unwrap();
    assert!(report.findings.is_empty(), "{:?}", report.findings);
    assert!(report.advisories.is_empty());
    assert_eq!(report.suppressed.len(), 130);
    assert!(report.suppressed.iter().all(|record| record.reason.len() < 256));
}

#[test]
fn restricted_actions_match_raw_and_normalized_repository_references() {
    let root = crate::test_support::rule_fixture_root(RULE_ID).join("action-budget");
    let rel = ".github/workflows/canonical-action-reference.yml";
    let path = root.join(rel);
    let sources = SourceStore::new(Arc::new(FileInventory::from_paths(std::slice::from_ref(&path))));
    let opts = compile(Options {
        restricted_labels: BTreeMap::from([(
            "fleet".into(),
            RestrictedLabelPolicy {
                disallow_services: false,
                disallowed_action_prefixes: vec![
                    "fixture-owner/fixture-action/tools@01234567".into(),
                    "fixture-owner//fixture-action\\other".into(),
                ],
            },
        )]),
        ..Options::default()
    })
    .unwrap();
    let scan = scan_workflow(&root, &path, rel, &sources, &opts, Unanalyzable::Report);
    let lines: Vec<_> = scan.diagnostics.findings.iter().map(|finding| finding.line).collect();
    assert_eq!(lines, [5, 6, 7]);
}

#[test]
fn workflow_uses_unicode_runner_identity_for_restrictions_and_exact_membership() {
    let root = crate::test_support::rule_fixture_root(RULE_ID).join("label-identity").canonicalize().unwrap();
    let paths = [root.join(".github/workflows/ci.yml")];
    let sources = SourceStore::new(Arc::new(FileInventory::from_paths(&paths)));
    let config = serde_yaml::from_str(
        "rules:\n  - rule: github-actions-runner-policy\n    scope: repository\n    options:\n      allowedLabels: ['fléét-σ']\n      exactLabelJobs: {'fléét-σ': ['ci.yml:build']}\n      restrictedLabels: {'fléét-σ': {disallowServices: true}}\n",
    ).unwrap();
    let diagnostics = diagnostics_with_files_and_sources(&root, &config, &paths, &sources, false).unwrap();
    assert_eq!(diagnostics.findings.len(), 2, "{:?}", diagnostics.findings);
    assert!(diagnostics.findings.iter().any(|finding| finding.message.contains("disallowed runner label")));
    assert!(diagnostics.findings.iter().any(|finding| finding.message.contains("must not declare `services`")));
    assert!(diagnostics.advisories.is_empty());
}
