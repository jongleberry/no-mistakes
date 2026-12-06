use super::super::scan;
use super::common::{deadline_fixture_source, deadline_options, lines_of, parsed, OPTIONS};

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
    use super::super::line::{nested_timeout_line, step_key_line};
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

#[test]
fn deadline_fixture_covers_unanalyzable_and_fractional_paths() {
    use no_mistakes_rule_kernel::file_diagnostics::Unanalyzable;
    let (_root, source, value) = deadline_fixture_source();
    let rel = ".github/workflows/ci.yml";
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
    let opts = super::super::Options {
        include: vec!["ci/**/*.yml".to_string()],
        ..Default::default()
    };
    assert_eq!(
        super::super::compile_options(opts).include,
        vec!["ci/**/*.yml".to_string()]
    );
}
