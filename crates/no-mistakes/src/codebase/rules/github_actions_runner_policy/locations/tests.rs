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
