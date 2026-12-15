use super::super::tests::{TestActionsHost, TestConfig};
use super::{check_with_files_and_sources, collect_config_errors, scan};
use crate::action_input_policy::{policy, Options};
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::PathBuf;

fn rule_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/github-actions-action-input-policy")
}

fn load_config(name: &str) -> TestConfig {
    let path = rule_root().join("configs").join(name);
    serde_yaml::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn workflow(case: &str) -> (PathBuf, PathBuf) {
    let root = rule_root().join("fixture").join(case);
    let name = if case == "invalid" {
        "broken.yml"
    } else {
        "widgets.yml"
    };
    (root.clone(), root.join(".github/workflows").join(name))
}

fn run_case(case: &str, config: &str) -> Vec<RuleFinding> {
    let (root, file) = workflow(case);
    let cfg = load_config(config);
    let host = TestActionsHost::new(&root, &cfg);
    check_with_files_and_sources(&host, &[file], false).unwrap()
}

const POLICY: &str = r#"
actions:
  - uses: example/publish-widget@v1
    require:
      keep-days: 1
      replace: true
"#;

#[test]
fn empty_actions_and_include_miss_stay_silent() {
    assert!(run_case("violations", "empty-actions.yml").is_empty());
    assert!(run_case("violations", "include-miss.yml").is_empty());
}

#[test]
fn invalid_yaml_and_missing_file_stay_silent() {
    assert!(run_case("invalid", "policy.yml").is_empty());
    let (root, file) = workflow("violations");
    let missing = file.with_file_name("absent.yml");
    let opts = policy::compile(serde_yaml::from_str::<Options>(POLICY).unwrap()).unwrap();
    let cfg = TestConfig::default();
    let host = TestActionsHost::new(&root, &cfg);
    assert!(scan::check_file(&host, &missing, &opts, false).is_empty());
}

#[test]
fn deferred_suppression_keeps_a_disabled_file_finding() {
    let (root, file) = workflow("disabled-file");
    let opts = policy::compile(serde_yaml::from_str::<Options>(POLICY).unwrap()).unwrap();
    let cfg = TestConfig::default();
    let host = TestActionsHost::new(&root, &cfg);
    let findings = scan::check_file(&host, &file, &opts, true);
    assert_eq!(findings.len(), 2, "{findings:?}");
}

#[test]
fn empty_file_list_is_silent() {
    let (root, _) = workflow("violations");
    let cfg = load_config("policy.yml");
    let host = TestActionsHost::new(&root, &cfg);
    assert!(check_with_files_and_sources(&host, &[], false)
        .unwrap()
        .is_empty());
}

#[test]
fn collect_config_errors_reports_filter_include_and_schema_errors() {
    let config: TestConfig = serde_yaml::from_str(
        r#"
rules:
  - rule: github-actions-action-input-policy
    scope: repository
    include: ["[unclosed"]
    options:
      include: ["[bad-glob"]
  - rule: github-actions-action-input-policy
    scope: repository
    options:
      actions: true
"#,
    )
    .unwrap();
    let mut errors = Vec::new();
    let root = std::path::Path::new("/repo");
    let host = TestActionsHost::new(root, &config);
    collect_config_errors(&host, None, &mut errors);
    let joined = errors.join("\n");
    assert!(joined.contains("[unclosed"), "{joined}");
    assert!(joined.contains("options.include"), "{joined}");
    assert!(joined.contains("options.actions"), "{joined}");
}
