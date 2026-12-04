use super::gha_kind;
use super::test_adapters::check_source;
use no_mistakes_rule_kernel::finding::RuleFinding;

const WORKFLOW: &str = ".github/workflows/ci.yml";

fn check(rel: &str, source: &str) -> Vec<RuleFinding> {
    check_source(rel, source, &default_hosts(), &[])
}

fn default_hosts() -> Vec<String> {
    super::DEFAULT_TRUSTED_HOSTS
        .iter()
        .map(|host| (*host).to_string())
        .collect()
}

#[test]
fn kinds_and_missing_sources_are_skipped() {
    assert_eq!(gha_kind(WORKFLOW), Some(false));
    assert!(gha_kind(".github/workflows/nested/ci.yaml").is_none());
    assert_eq!(gha_kind(".github/actions/fetch/action.yml"), Some(true));
    assert!(gha_kind("docs/ci.yml").is_none());
    assert!(check("README.md", "run: curl https://example.invalid/a.tgz\n").is_empty());
    assert!(check(WORKFLOW, "jobs: [\n").is_empty());
}

#[test]
fn unverified_downloads_name_the_url_and_the_fix() {
    let source = "\
on: push
jobs:
  build:
    steps:
      - run: curl -fsSL https://example.invalid/a.tgz -o a.tgz
";
    let findings = check(WORKFLOW, source);
    assert_eq!(findings.len(), 1, "{findings:?}");
    assert!(findings[0]
        .message
        .contains("https://example.invalid/a.tgz"));
    assert!(findings[0].message.contains("can change between runs"));
    assert!(findings[0].message.contains("sha256sum -c"));
    assert!(findings[0]
        .message
        .contains("integrity-check: skip reason=<slug>"));
    assert_eq!(findings[0].line, 5);
}

#[test]
fn trusted_hosts_checksums_verifiers_and_helpers() {
    let source = "\
on: push
jobs:
  build:
    steps:
      - run: |
          BASE_URL=\"https://example.invalid\"
          curl -fsSL \"$BASE_URL/b.tgz\" -o b.tgz
      - run: ci_download_to out https://example.invalid/tool.tgz
";
    let hosts = default_hosts();
    let plain = check_source(WORKFLOW, source, &hosts, &[]);
    assert_eq!(plain.len(), 1, "{plain:?}");
    assert!(
        plain[0].message.contains("https://example.invalid/b.tgz"),
        "{plain:?}"
    );
    let helped = check_source(WORKFLOW, source, &hosts, &["ci_download_to".to_string()]);
    assert_eq!(helped.len(), 2, "{helped:?}");
    let replaced = check_source(WORKFLOW, source, &["example.invalid".to_string()], &[]);
    assert!(replaced.is_empty(), "{replaced:?}");
}

#[test]
fn port_and_bracket_hosts_replace_the_defaults() {
    // Output cases moved to cli_gha_snapshot_download_integrity.
    let silenced = check_source(
        WORKFLOW,
        "on: push\njobs:\n  build:\n    steps:\n      - run: 'curl -fsSL https://[::1]/silent.tgz'\n",
        &["::1".to_string()],
        &[],
    );
    assert!(silenced.is_empty(), "{silenced:?}");
}

#[test]
fn step_item_line_is_the_dash_not_the_run_key() {
    let source = "\
on: push
jobs:
  build:
    steps:
    - run: curl -fsSL https://example.invalid/a.tgz
    - name: fetch
      run: curl -fsSL https://example.invalid/b.tgz
";
    let runs = crate::script_expressions::step_run_lines(source, false);
    assert_eq!(runs.len(), 2, "{source}");
    let lines: Vec<_> = source.lines().collect();
    assert!(
        lines[runs[0].item_line - 1]
            .trim_start()
            .starts_with("- run:"),
        "{}",
        lines[runs[0].item_line - 1]
    );
    assert!(
        lines[runs[1].item_line - 1]
            .trim_start()
            .starts_with("- name:"),
        "{}",
        lines[runs[1].item_line - 1]
    );
}

#[test]
fn word_scanner_handles_escaped_ansi_c_nested_heredocs_and_arithmetic_shift() {
    let escaped = super::words::parse("echo \\$'a\\' && echo ok\n");
    assert!(!escaped.unterminated_quote);
    assert_eq!(escaped.commands.len(), 2);

    let even_slashes = super::words::parse("echo \\\\$'a\\'b' && echo ok\n");
    assert!(!even_slashes.unterminated_quote);
    assert_eq!(even_slashes.commands.len(), 2);

    let nested = super::words::parse(
        "echo \"$(cat <<EOF; echo $(\n  echo inner\n)\ndon't break\nEOF\n)\"\necho ok\n",
    );
    assert!(!nested.unterminated_substitution);
    assert_eq!(nested.commands.len(), 2);

    let subshell_heredoc =
        super::words::parse("echo \"$( ( cat <<EOF )\ndon't break\nEOF\n)\"\necho ok\n");
    assert!(!subshell_heredoc.unterminated_substitution);
    assert_eq!(subshell_heredoc.commands.len(), 2);

    let arith = super::words::parse(
        "echo \"$(( (1 << SHIFT\n) + $(cat <<EOF-JSON\nEOF\ndon't\nEOF-JSON\n) ))\"\necho ok\n",
    );
    assert!(!arith.unterminated_substitution);
    assert_eq!(arith.commands.len(), 2);

    let empty_delim = super::words::parse("echo \"$(cat << ; echo hi)\"\n");
    assert!(!empty_delim.unterminated_substitution);

    let quoted_empty = super::words::parse("echo \"$(cat <<''\ndon't break\n\n)\"\necho ok\n");
    assert!(!quoted_empty.unterminated_substitution);
    assert_eq!(quoted_empty.commands.len(), 2);

    let pid_quote = super::words::parse("echo $$'a\\' && echo ok\n");
    assert!(!pid_quote.unterminated_quote);
    assert_eq!(pid_quote.commands.len(), 2);
}

#[test]
fn shell_writes_shadow_workflow_urls_without_hiding_literal_downloads() {
    let source = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/github-actions-download-integrity/fixture/env-write-controls.yml"
    ));
    let findings = check(WORKFLOW, source);
    assert_eq!(findings.len(), 2, "{findings:?}");
    assert_eq!(findings[0].line, 9);
    assert!(findings[0]
        .message
        .contains("https://example.invalid/from-env"));
    assert_eq!(findings[1].line, 34);
    assert!(findings[1]
        .message
        .contains("https://example.invalid/literal"));
}
