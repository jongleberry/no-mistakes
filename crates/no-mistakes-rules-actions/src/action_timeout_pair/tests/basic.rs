use super::super::{compile_options, wrapper_rel, Options, UsesSpec};
use super::common::{parsed, OPTIONS};
use std::path::{Path, PathBuf};

#[test]
fn empty_file_list_is_silent() {
    assert!(parsed(".github/workflows/ci.yml", "jobs: {}", OPTIONS).is_empty());
}

#[test]
fn quoted_or_wrong_step_timeout_is_a_finding() {
    let source = r#"
jobs:
  deploy:
    steps:
      - name: local
        uses: ./.github/actions/setup-aws
        timeout-minutes: "2"
      - name: oversized
        uses: ./.github/actions/setup-aws
        timeout-minutes: 10
"#;
    let findings = parsed(".github/workflows/ci.yml", source, OPTIONS);
    assert_eq!(findings.len(), 2, "{findings:?}");
}

#[test]
fn direct_third_party_requires_nested_number() {
    let source = r#"
jobs:
  deploy:
    steps:
      - uses: aws-actions/configure-aws-credentials@v4
        timeout-minutes: 2
"#;
    let findings = parsed(".github/workflows/ci.yml", source, OPTIONS);
    assert!(
        findings
            .iter()
            .any(|finding| finding.message.contains("action-timeout-s")),
        "{findings:?}"
    );
}

#[test]
fn prefix_match_is_case_insensitive_and_strips_slash() {
    let source = r#"
jobs:
  deploy:
    steps:
      - uses: AWS-Actions/configure-aws-credentials@v4
        timeout-minutes: 2
        with:
          action-timeout-s: 90
      - uses: ./.github/actions/setup-aws/
        timeout-minutes: 2
"#;
    assert!(parsed(".github/workflows/ci.yml", source, OPTIONS).is_empty());
}

#[test]
fn wrapper_composite_still_requires_nested_input() {
    let source = r#"
runs:
  using: composite
  steps:
    - name: inner
      uses: aws-actions/configure-aws-credentials@v4
"#;
    let findings = parsed(".github/actions/setup-aws/action.yml", source, OPTIONS);
    assert_eq!(findings.len(), 1, "{findings:?}");
    assert!(findings[0].message.contains("action-timeout-s"));
}

#[test]
fn forbid_nested_false_allows_other_composites() {
    let source = r#"
runs:
  using: composite
  steps:
    - uses: ./.github/actions/setup-aws
"#;
    let yaml = r#"
uses:
  - ./.github/actions/setup-aws
forbidNestedInComposite: false
"#;
    assert!(parsed(".github/actions/other/action.yml", source, yaml).is_empty());
}

#[test]
fn run_text_and_unrelated_uses_are_ignored() {
    let source = r#"
jobs:
  deploy:
    steps:
      - run: echo aws-actions/configure-aws-credentials
      - uses: actions/checkout@v4
      - ~
      - name: ok
        uses: ./.github/actions/setup-aws
        timeout-minutes: 2
"#;
    assert!(parsed(".github/workflows/ci.yml", source, OPTIONS).is_empty());
}

#[test]
fn scalar_jobs_and_non_composite_are_silent() {
    assert!(parsed("ci.yml", "name: ci\n", OPTIONS).is_empty());
    assert!(parsed(
        ".github/actions/docker/action.yml",
        "runs:\n  using: docker\n  steps:\n    - uses: ./.github/actions/setup-aws\n",
        OPTIONS
    )
    .is_empty());
}

#[test]
fn yaml_helpers_cover_literals_and_labels() {
    use super::super::yaml::{literal_u64, normalize_uses, step_label, yaml_got};
    use serde_yaml::Value;
    assert_eq!(literal_u64(&Value::Bool(true)), None);
    assert_eq!(literal_u64(&Value::Number((-1i64).into())), None);
    assert_eq!(literal_u64(&Value::Number(2u64.into())), Some(2));
    assert_eq!(normalize_uses(" ./path/ "), "./path");
    assert_eq!(step_label(&serde_yaml::Mapping::new(), 2), "step #3");
    assert_eq!(
        wrapper_rel(
            Path::new("/repo"),
            Path::new("/repo/packages/app/.github/actions/setup-aws/action.yml"),
            &[PathBuf::from("/repo/packages/app")],
        ),
        ".github/actions/setup-aws/action.yml"
    );
    assert_eq!(
        wrapper_rel(
            Path::new("/repo"),
            Path::new("/elsewhere/action.yml"),
            &[PathBuf::from("/repo/packages/app")],
        ),
        "/elsewhere/action.yml"
    );
    assert_eq!(yaml_got(None), "null");
    assert_eq!(yaml_got(Some(&Value::Bool(true))), "true");
    assert_eq!(yaml_got(Some(&Value::Number(90u64.into()))), "90");
    assert_eq!(yaml_got(Some(&Value::String("90".to_string()))), "\"90\"");
    assert_eq!(yaml_got(Some(&Value::Sequence(Vec::new()))), "non-literal");
    assert!(Options::default().forbid_nested_in_composite);
    assert!(Options::default().uses.is_empty());
    let uses = compile_options(serde_yaml::from_str(OPTIONS).unwrap()).uses;
    assert_eq!(
        compile_options(serde_yaml::from_str("uses: ['', '  ', './x']\n").unwrap())
            .uses
            .len(),
        1
    );
    assert!(super::super::yaml::is_local_wrapper(
        ".github/actions/setup-aws/action.yml",
        &uses
    ));
    assert!(super::super::yaml::is_local_wrapper(
        ".github/actions/setup-aws/action.yaml",
        &uses
    ));
    assert!(!super::super::yaml::is_local_wrapper(
        ".github/actions/setup-aws/nested/action.yml",
        &uses
    ));
    assert!(!super::super::yaml::is_local_wrapper(
        ".github/actions/setup-aws/action.yml",
        &[UsesSpec::Prefix(
            "aws-actions/configure-aws-credentials@".into()
        )]
    ));
    assert!(!super::super::yaml::is_local_wrapper(
        ".github/actions/setup-aws/action.yml",
        &[UsesSpec::Exact(".github/actions/setup-aws".into())]
    ));
    assert!(super::super::yaml::is_local_wrapper(
        ".github/actions/setup-aws/action.yml",
        &[UsesSpec::Exact(
            "./.github/actions/setup-aws/action.yml".into()
        )]
    ));
}

#[test]
fn missing_timeout_options_skip_those_checks() {
    let source = r#"
jobs:
  1:
    steps:
      - uses: ./.github/actions/setup-aws
  skipped: not-a-mapping
  nosteps:
    runs-on: ubuntu-slim
  ok:
    steps:
      - not-a-mapping
      - uses: aws-actions/configure-aws-credentials@v4
"#;
    let yaml = r#"
uses:
  - ./.github/actions/setup-aws
  - aws-actions/configure-aws-credentials@
"#;
    assert!(parsed("ci.yml", source, yaml).is_empty());
}

#[test]
fn nested_input_without_seconds_skips_nested_check() {
    let source = r#"
jobs:
  deploy:
    steps:
      - uses: aws-actions/configure-aws-credentials@v4
        timeout-minutes: 2
"#;
    let yaml = r#"
uses:
  - aws-actions/configure-aws-credentials@
stepTimeoutMinutes: 2
nestedInput: action-timeout-s
"#;
    assert!(parsed("ci.yml", source, yaml).is_empty());
}

#[test]
fn composite_without_steps_or_uses_is_silent() {
    assert!(parsed(
        ".github/actions/other/action.yml",
        "runs:\n  using: composite\n",
        OPTIONS
    )
    .is_empty());
    let source = r#"
runs:
  using: composite
  steps:
    - ~
    - run: echo hi
    - uses: actions/checkout@v4
"#;
    assert!(parsed(".github/actions/other/action.yml", source, OPTIONS).is_empty());
}

#[test]
fn rule_id_is_stable() {
    assert_eq!(
        super::common::rule_id(),
        "github-actions-action-timeout-pair"
    );
}
