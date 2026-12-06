use super::super::tests::support::{
    deadline_fixture_source, deadline_options, lines_of, parsed, OPTIONS,
};
use super::check_parsed;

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
    let report = check_parsed(
        rel,
        rel,
        &source,
        &value,
        &deadline_options(true, Unanalyzable::Report),
    );
    assert_eq!(report.findings.len(), 7, "{:?}", report.findings);
    assert!(report.advisories.is_empty(), "{:?}", report.advisories);
    let advise = check_parsed(
        rel,
        rel,
        &source,
        &value,
        &deadline_options(true, Unanalyzable::Advise),
    );
    assert_eq!(advise.findings.len(), 3, "{:?}", advise.findings);
    assert_eq!(advise.advisories.len(), 4, "{:?}", advise.advisories);
    let ignore = check_parsed(
        rel,
        rel,
        &source,
        &value,
        &deadline_options(true, Unanalyzable::Ignore),
    );
    assert_eq!(ignore.findings.len(), 3, "{:?}", ignore.findings);
    assert!(ignore.advisories.is_empty(), "{:?}", ignore.advisories);
    let off = check_parsed(
        rel,
        rel,
        &source,
        &value,
        &deadline_options(false, Unanalyzable::Report),
    );
    assert!(off.findings.is_empty(), "{:?}", off.findings);
}
