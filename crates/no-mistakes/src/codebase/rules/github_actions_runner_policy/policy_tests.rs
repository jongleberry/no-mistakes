use super::scan::scan_workflow;
use super::{check, RULE_ID};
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
                disallowed_action_prefixes: vec![
                    "fixture-owner/".into(),
                    "./.github/actions/équipe".into(),
                ],
            },
        )]),
        ..Options::default()
    })
    .unwrap();
    for mode in [
        Unanalyzable::Report,
        Unanalyzable::Advise,
        Unanalyzable::Ignore,
    ] {
        for name in names {
            let rel = format!(".github/workflows/{name}");
            let scan = scan_workflow(&root, &root.join(&rel), &rel, &sources, &opts, mode);
            let expected = usize::from(name == "audit-cap.yml");
            assert_eq!(scan.diagnostics.findings.len(), expected, "{name} {mode:?}");
            assert!(scan.diagnostics.advisories.is_empty(), "{name} {mode:?}");
            let retained = if name == "audit-file.yml" { 128 } else { 130 };
            assert_eq!(
                scan.diagnostics.suppressed.len(),
                retained,
                "{name} {mode:?}"
            );
            assert!(scan.diagnostics.suppressed[128..]
                .iter()
                .all(|r| r.reason.contains("detail budget was exhausted")));
            if expected == 1 {
                assert_eq!(scan.diagnostics.findings[0].line, 136);
                assert!(scan.diagnostics.findings[0]
                    .message
                    .contains("./.github/actions/Équipe/run"));
            }
        }
    }
}
