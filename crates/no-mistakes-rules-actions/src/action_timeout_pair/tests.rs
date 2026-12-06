use super::{compile_options, scan, wrapper_rel, Options, UsesSpec, RULE_ID};
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::{Path, PathBuf};

const OPTIONS: &str = r#"
uses:
  - ./.github/actions/setup-aws
  - aws-actions/configure-aws-credentials@
stepTimeoutMinutes: 2
nestedInput: action-timeout-s
nestedTimeoutSeconds: 90
forbidNestedInComposite: true
"#;

fn parsed(rel: &str, source: &str, yaml: &str) -> Vec<RuleFinding> {
    let opts = compile_options(serde_yaml::from_str(yaml).unwrap());
    let value = serde_yaml::from_str(source).unwrap();
    scan::check_parsed(rel, rel, source, &value, &opts).findings
}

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
    use super::yaml::{literal_u64, normalize_uses, step_label, yaml_got};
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
    assert!(super::yaml::is_local_wrapper(
        ".github/actions/setup-aws/action.yml",
        &uses
    ));
    assert!(super::yaml::is_local_wrapper(
        ".github/actions/setup-aws/action.yaml",
        &uses
    ));
    assert!(!super::yaml::is_local_wrapper(
        ".github/actions/setup-aws/nested/action.yml",
        &uses
    ));
    assert!(!super::yaml::is_local_wrapper(
        ".github/actions/setup-aws/action.yml",
        &[UsesSpec::Prefix(
            "aws-actions/configure-aws-credentials@".into()
        )]
    ));
    assert!(!super::yaml::is_local_wrapper(
        ".github/actions/setup-aws/action.yml",
        &[UsesSpec::Exact(".github/actions/setup-aws".into())]
    ));
    assert!(super::yaml::is_local_wrapper(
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
    assert_eq!(RULE_ID, "github-actions-action-timeout-pair");
}
fn lines_of(source: &str, needle: &str) -> Vec<usize> {
    source
        .lines()
        .enumerate()
        .filter(|(_, line)| line.contains(needle))
        .map(|(index, _)| index + 1)
        .collect()
}

#[test]
fn missing_nested_timeout_is_on_the_violating_step() {
    let source = r#"
jobs:
  deploy:
    steps:
      - uses: aws-actions/configure-aws-credentials@v4
        timeout-minutes: 2
        with:
          action-timeout-s: 90
      - uses: aws-actions/configure-aws-credentials@v4
        timeout-minutes: 2
"#;
    let findings = parsed(".github/workflows/ci.yml", source, OPTIONS);
    assert_eq!(findings.len(), 1, "{findings:?}");
    assert_eq!(
        findings[0].line,
        lines_of(source, "configure-aws-credentials")[1]
    );
}

#[test]
fn nested_timeout_line_falls_back_without_steps_or_keys() {
    use super::line::{nested_timeout_line, step_key_line};
    assert_eq!(
        nested_timeout_line("name: ci\n", "missing", 0, "action-timeout-s"),
        1
    );
    let jobs_without_target = "jobs:\n  other:\n    steps:\n      - uses: x\nname: ci\n";
    assert_eq!(
        nested_timeout_line(jobs_without_target, "deploy", 0, "action-timeout-s"),
        1
    );
    let no_steps = "jobs:\n  deploy:\n    name: only\n";
    assert_eq!(
        nested_timeout_line(no_steps, "deploy", 0, "action-timeout-s"),
        1
    );
    let with_only = "runs:\n  using: composite\n  steps:\n    - with:\n        role: x\n";
    assert_eq!(
        nested_timeout_line(with_only, "(composite)", 0, "action-timeout-s"),
        4
    );
    let name_only =
        "jobs:\n  deploy:\n    steps:\n      - name: only\n        timeout-minutes: 2\n";
    assert_eq!(
        nested_timeout_line(name_only, "deploy", 0, "action-timeout-s"),
        4
    );
    let gapped = "jobs:\n  deploy:\n    steps:\n      - uses: x\n\n      - uses: y\n";
    assert_eq!(
        nested_timeout_line(gapped, "deploy", 0, "action-timeout-s"),
        4
    );
    assert_eq!(
        nested_timeout_line(gapped, "deploy", 1, "action-timeout-s"),
        6
    );
    assert_eq!(
        nested_timeout_line(gapped, "deploy", 8, "action-timeout-s"),
        1
    );
    assert_eq!(
        nested_timeout_line(gapped, "missing", 0, "action-timeout-s"),
        1
    );
    let ended = "jobs:\n  deploy:\n    steps:\n      - uses: x\n    env:\n      FOO: 1\n";
    assert_eq!(
        nested_timeout_line(ended, "deploy", 3, "action-timeout-s"),
        1
    );
    assert_eq!(
        step_key_line("name: ci\n", "missing", 0, "timeout-minutes"),
        1
    );
}

#[test]
fn job_lookup_ignores_env_keys_before_and_inside_jobs() {
    let source = r#"
env:
  deploy: production
jobs:

  setup:
    env:
      deploy: nested
    steps:
      - uses: aws-actions/configure-aws-credentials@v4
        timeout-minutes: 2
        with:
          action-timeout-s: 90
  deploy:
    steps:
      - uses: aws-actions/configure-aws-credentials@v4
        timeout-minutes: 2
"#;
    let findings = parsed(".github/workflows/ci.yml", source, OPTIONS);
    assert_eq!(findings.len(), 1, "{findings:?}");
    assert_eq!(
        findings[0].line,
        lines_of(source, "configure-aws-credentials")[1]
    );
}

#[test]
fn nested_timeout_line_skips_nested_lists_and_later_jobs() {
    let source = r#"
jobs:
  deploy:
    steps:
      - uses: aws-actions/configure-aws-credentials@v4
        timeout-minutes: 2
        with:
          action-timeout-s: 90
          items:
            - one
      - uses: aws-actions/configure-aws-credentials@v4
        timeout-minutes: 2
  other:
    name: x
"#;
    let findings = parsed(".github/workflows/ci.yml", source, OPTIONS);
    assert_eq!(findings.len(), 1, "{findings:?}");
    assert_eq!(
        findings[0].line,
        lines_of(source, "configure-aws-credentials")[1]
    );
}

#[test]
fn nested_composite_under_wrapper_dir_is_forbidden() {
    let source = r#"
runs:
  using: composite
  steps:
    - uses: ./.github/actions/setup-aws
"#;
    let findings = parsed(
        ".github/actions/setup-aws/nested/action.yml",
        source,
        OPTIONS,
    );
    assert_eq!(findings.len(), 1, "{findings:?}");
    assert!(findings[0].message.contains("nests a configured action"));
}

#[test]
fn wrapper_action_yaml_still_requires_nested_input() {
    let source = r#"
runs:
  using: composite
  steps:
    - name: inner
      uses: aws-actions/configure-aws-credentials@v4
"#;
    let findings = parsed(".github/actions/setup-aws/action.yaml", source, OPTIONS);
    assert_eq!(findings.len(), 1, "{findings:?}");
    assert!(findings[0].message.contains("action-timeout-s"));
    assert_eq!(findings[0].line, 6);
}

#[test]
fn forbid_nested_false_still_checks_third_party_nested_input() {
    let source = r#"
runs:
  using: composite
  steps:
    - uses: aws-actions/configure-aws-credentials@v4
"#;
    let yaml = r#"
uses:
  - ./.github/actions/setup-aws
  - aws-actions/configure-aws-credentials@
nestedInput: action-timeout-s
nestedTimeoutSeconds: 90
forbidNestedInComposite: false
"#;
    let findings = parsed(".github/actions/other/action.yml", source, yaml);
    assert_eq!(findings.len(), 1, "{findings:?}");
    assert!(findings[0].message.contains("action-timeout-s"));
}

#[test]
fn timeout_minutes_line_is_on_the_violating_step() {
    let source = r#"
jobs:
  deploy:
    steps:
      - uses: aws-actions/configure-aws-credentials@v4
        timeout-minutes: 2
        with:
          action-timeout-s: 90
      - uses: aws-actions/configure-aws-credentials@v4
        with:
          action-timeout-s: 90
"#;
    let findings = parsed(".github/workflows/ci.yml", source, OPTIONS);
    assert_eq!(findings.len(), 1, "{findings:?}");
    assert_eq!(
        findings[0].line,
        lines_of(source, "configure-aws-credentials")[1]
    );
}

fn deadline_options(
    nested_below: bool,
    unanalyzable: no_mistakes_rule_kernel::file_diagnostics::Unanalyzable,
) -> super::CompiledOptions {
    let opts = super::Options {
        uses: vec!["example/deadline-action@".to_string()],
        nested_input: "timeout-seconds".to_string(),
        nested_below_step_timeout: nested_below,
        ..Default::default()
    };
    let mut compiled = compile_options(opts);
    compiled.unanalyzable = unanalyzable;
    compiled
}

#[test]
fn deadline_fixture_covers_unanalyzable_and_fractional_paths() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/github-actions-action-timeout-pair/fixture/deadline");
    let source = std::fs::read_to_string(root.join(".github/workflows/ci.yml")).unwrap();
    let value: serde_yaml::Value = serde_yaml::from_str(&source).unwrap();
    let rel = ".github/workflows/ci.yml";
    use no_mistakes_rule_kernel::file_diagnostics::Unanalyzable;
    let report = scan::check_parsed(
        rel,
        rel,
        &source,
        &value,
        &deadline_options(true, Unanalyzable::Report),
    );
    assert_eq!(report.findings.len(), 7, "{:?}", report.findings);
    assert!(report.advisories.is_empty(), "{:?}", report.advisories);
    let advise = scan::check_parsed(
        rel,
        rel,
        &source,
        &value,
        &deadline_options(true, Unanalyzable::Advise),
    );
    assert_eq!(advise.findings.len(), 3, "{:?}", advise.findings);
    assert_eq!(advise.advisories.len(), 4, "{:?}", advise.advisories);
    let ignore = scan::check_parsed(
        rel,
        rel,
        &source,
        &value,
        &deadline_options(true, Unanalyzable::Ignore),
    );
    assert_eq!(ignore.findings.len(), 3, "{:?}", ignore.findings);
    assert!(ignore.advisories.is_empty(), "{:?}", ignore.advisories);
    let off = scan::check_parsed(
        rel,
        rel,
        &source,
        &value,
        &deadline_options(false, Unanalyzable::Report),
    );
    assert!(off.findings.is_empty(), "{:?}", off.findings);
}

#[test]
fn explicit_include_replaces_defaults() {
    let opts = super::Options {
        include: vec!["ci/**/*.yml".to_string()],
        ..Default::default()
    };
    assert_eq!(
        compile_options(opts).include,
        vec!["ci/**/*.yml".to_string()]
    );
}
