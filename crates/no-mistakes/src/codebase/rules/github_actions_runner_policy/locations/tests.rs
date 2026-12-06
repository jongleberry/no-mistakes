use super::super::{check, RULE_ID};
use super::WorkflowLocations;
use crate::codebase::yaml_document::Document;
use crate::config::v2::NoMistakesConfig;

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
fn action_location_uses_step_line_when_uses_is_absent() {
    let root = crate::test_support::rule_fixture_root(RULE_ID).join("services/actions.yml");
    let source = std::fs::read_to_string(root).unwrap();
    let doc = Document::parse_with_scalars(&source).unwrap();
    let job = doc.field(doc.roots()[0], "mixed_case").unwrap();
    let steps_id = doc.field(job, "steps").unwrap();
    let steps = doc.sequence(steps_id).unwrap();
    assert_eq!(
        WorkflowLocations::step_uses_line(&doc, job, steps_id, steps[0]),
        3
    );
    assert_eq!(
        WorkflowLocations::step_uses_line(&doc, job, steps_id, steps[4]),
        7
    );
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
