use super::policy;
use super::{check_with_files, scan, Options};
use crate::config::v2::NoMistakesConfig;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::PathBuf;

fn rule_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/github-actions-action-input-policy")
}

fn load_config(name: &str) -> NoMistakesConfig {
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
    check_with_files(&root, &load_config(config), &[file]).unwrap()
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
    let sources = super::super::source_store_for_files(std::slice::from_ref(&missing));
    assert!(scan::check_file(&root, &missing, &opts, &sources, false).is_empty());
}

#[test]
fn deferred_suppression_keeps_a_disabled_file_finding() {
    let (root, file) = workflow("disabled-file");
    let opts = policy::compile(serde_yaml::from_str::<Options>(POLICY).unwrap()).unwrap();
    let sources = super::super::source_store_for_files(std::slice::from_ref(&file));
    let findings = scan::check_file(&root, &file, &opts, &sources, true);
    assert_eq!(findings.len(), 2, "{findings:?}");
}

#[test]
fn empty_file_list_is_silent() {
    let (root, _) = workflow("violations");
    assert!(check_with_files(&root, &load_config("policy.yml"), &[])
        .unwrap()
        .is_empty());
}

#[test]
fn collect_config_errors_reports_filter_include_and_schema_errors() {
    let config: NoMistakesConfig = serde_yaml::from_str(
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
    super::collect_config_errors(root, None, &config, &mut errors);
    let config_path = root.join(".no-mistakes.yml");
    let mut with_location = Vec::new();
    super::collect_config_errors(root, Some(&config_path), &config, &mut with_location);
    assert_eq!(
        with_location,
        errors
            .iter()
            .map(|error| format!(".no-mistakes.yml: {error}"))
            .collect::<Vec<_>>()
    );
    let joined = errors.join("\n");
    assert!(joined.contains("[unclosed"), "{joined}");
    assert!(joined.contains("options.include"), "{joined}");
    assert!(joined.contains("options.actions"), "{joined}");
}
