use crate::codebase::yaml_document::Document;
use super::*;
use crate::config::v2::{
    schema::{RuleDef, RuleScope},
    NoMistakesConfig,
};
use std::path::Path;

fn check_file(
    path: &Path,
    root: &Path,
    exclude_set: &GlobSet,
    uses_re: &Regex,
    sha_re: &Regex,
    version_re: &Regex,
) -> Vec<RuleFinding> {
    let sources = crate::codebase::rules::source_store_for_files(&[path.to_path_buf()]);
    check_file_with_sources(
        path,
        root,
        exclude_set,
        (uses_re, sha_re, version_re),
        false,
        &sources,
    )
}

fn fixture(path: &str) -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/github-actions-pinned-hash/fixture")
        .join(path)
}

fn config_with_options(yaml: &str) -> NoMistakesConfig {
    let mut config = NoMistakesConfig::default();
    config.rules.push(RuleDef {
        rule: RULE_ID.to_string(),
        scope: Some(RuleScope::Repository),
        options: serde_yaml::from_str(yaml).unwrap(),
        ..Default::default()
    });
    config
}

fn case_root(name: &str) -> std::path::PathBuf {
    crate::codebase::ts_resolver::normalize_path(
        &crate::test_support::rule_fixture_root("github-actions-pinned-hash")
            .join("cases")
            .join(name),
    )
}

// Output cases moved to cli_gha_snapshot_pinned_hash.

#[test]
fn non_workflow_yaml_not_checked() {
    let root = case_root("non-workflow-yaml");
    let path = root.join("config.yml");
    let (uses_re, sha_re, version_re) = build_patterns();
    let exclude_set = build_exclude_globset(&[]);
    let findings = check_file(&path, &root, &exclude_set, &uses_re, &sha_re, &version_re);
    assert!(
        findings.is_empty(),
        "non-workflow yaml should not be checked"
    );
}

#[test]
fn multiple_violations_reported() {
    // Keep valid YAML here; malformed-workflow uncertainty has its own saved regression.
    let root = crate::test_support::rule_fixture_root("file-input-analysis");
    let path = root.join(".github/workflows/multiple-unpinned.yml");
    let (uses_re, sha_re, version_re) = build_patterns();
    let findings = check_file(
        &path,
        &root,
        &build_exclude_globset(&[]),
        &uses_re,
        &sha_re,
        &version_re,
    );
    assert_eq!(findings.len(), 2, "expected 2 violations: {findings:?}");
}

#[test]
fn check_entry_point_uses_discovery() {
    // smoke-test the public `check()` entry point; uses the pass fixture
    // which enables the rule and has only pinned actions
    let root = fixture("pass");
    let config = config_with_options("{}");
    let findings = super::check(&root, &config).unwrap();
    assert!(findings.is_empty(), "unexpected findings: {findings:?}");
}

#[test]
fn non_yaml_extension_not_checked() {
    // A file with a non-yml/yaml extension in .github/workflows/ must be skipped
    let root = case_root("non-yaml-extension");
    let path = root.join(".github/workflows/ci.sh");
    let (uses_re, sha_re, version_re) = build_patterns();
    let exclude_set = build_exclude_globset(&[]);
    let findings = check_file(&path, &root, &exclude_set, &uses_re, &sha_re, &version_re);
    assert!(
        findings.is_empty(),
        "non-yaml extension should not be checked"
    );
}

#[test]
fn composite_action_yaml_extension_checked() {
    // .github/actions/**/action.yaml (note: .yaml not .yml) must be checked
    let root = case_root("composite-action-yaml");
    let path = root.join(".github/actions/my-action/action.yaml");
    let (uses_re, sha_re, version_re) = build_patterns();
    let exclude_set = build_exclude_globset(&[]);
    let findings = check_file(&path, &root, &exclude_set, &uses_re, &sha_re, &version_re);
    assert_eq!(findings.len(), 1, "composite action.yaml must be checked");
}

#[test]
fn unreadable_file_reports_unanalyzable_input() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join(".github/workflows/missing.yml");
    let (uses_re, sha_re, version_re) = build_patterns();
    let exclude_set = build_exclude_globset(&[]);
    let findings = check_file(
        &path,
        tmp.path(),
        &exclude_set,
        &uses_re,
        &sha_re,
        &version_re,
    );
    assert_eq!(findings.len(), 1);
    assert_eq!(findings[0].target.as_deref(), Some("unanalyzable"));
}

#[test]
fn malformed_yaml_fallback_retains_simple_unpinned_uses_findings() {
    let (uses_re, sha_re, version_re) = build_patterns();
    let content = "\
- uses: ./local
- uses: \"actions/checkout@v4\"
- uses: 'actions/setup-node@v4'
jobs: [
";
    let mut findings = Vec::new();
    append_malformed_uses(
        content,
        ".github/workflows/bad.yml",
        &uses_re,
        &sha_re,
        &version_re,
        1,
        &mut findings,
    );
    let lines: Vec<usize> = findings.iter().map(|finding| finding.line).collect();
    assert_eq!(lines, vec![2, 3], "{findings:?}");
}

#[test]
fn comment_parser_failure_falls_back_and_reports_unanalyzable() {
    let root = case_root("many-comments");
    let path = root.join(".github/workflows/ci.yml");
    let (uses_re, sha_re, version_re) = build_patterns();
    let findings = check_file(
        &path,
        &root,
        &build_exclude_globset(&[]),
        &uses_re,
        &sha_re,
        &version_re,
    );
    assert!(
        findings
            .iter()
            .any(|finding| finding.message.contains("actions/checkout@v4")),
        "expected fallback pin finding, got {findings:?}"
    );
    assert!(
        findings
            .iter()
            .any(|finding| finding.target.as_deref() == Some("unanalyzable")),
        "expected unanalyzable diagnostic, got {findings:?}"
    );
}

#[test]
fn parallel_image_alias_budget_stops_and_reports_unanalyzable() {
    let source = "\
defs:
  a: &a
    - uses: docker://alpine@sha256:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef
  b: &b
    - parallel: *a
    - parallel: *a
  c: &c
    - parallel: *b
    - parallel: *b
  d: &d
    - parallel: *c
    - parallel: *c
  e: &e
    - parallel: *d
    - parallel: *d
  f: &f
    - parallel: *e
    - parallel: *e
  g: &g
    - parallel: *f
    - parallel: *f
  h: &h
    - parallel: *g
    - parallel: *g
  i: &i
    - parallel: *h
    - parallel: *h
  j: &j
    - parallel: *i
    - parallel: *i
  k: &k
    - parallel: *j
    - parallel: *j
  l: &l
    - parallel: *k
    - parallel: *k
  m: &m
    - parallel: *l
    - parallel: *l
  n: &n
    - parallel: *m
    - parallel: *m
  o: &o
    - parallel: *n
    - parallel: *n
  p: &p
    - parallel: *o
    - parallel: *o
  q: &q
    - parallel: *p
    - parallel: *p
  r: &r
    - parallel: *q
    - parallel: *q
jobs:
  build:
    steps:
      - parallel: *r
";
    let (doc, incomplete) = Document::parse_with_comments(source);
    assert_eq!(incomplete, None);
    let mut findings = Vec::new();
    yaml_images::append_images(&doc, ".github/workflows/ci.yml", &mut findings);
    assert!(
        findings.iter().any(|finding| {
            finding.target.as_deref() == Some("unanalyzable")
                && finding.message.contains("YAML image traversal exceeded its budget")
        }),
        "expected budget diagnostic, got {findings:?}"
    );
    assert!(findings.len() < 100_000);
}

#[test]
fn parallel_image_alias_byte_budget_stops_and_reports_unanalyzable() {
    let huge_image = format!("docker://example.com/{}:latest", "a".repeat(40_000));
    let mut source = format!("x-defs:\n  base: &base\n    - uses: {huge_image}\n  container: &container postgres:17\njobs:\n  build:\n    steps:\n");
    for _ in 0..40 {
        source.push_str("      - parallel: *base\n");
    }
    source.push_str("  later:\n    container: redis:7\n    services:\n      cache:\n        image: memcached:1\n    steps:\n      - uses: docker://alpine:3\n      - uses: docker://skipped:1\n");
    source.push_str("  later-alias:\n    container: *container\n");
    let (doc, incomplete) = Document::parse_with_comments(&source);
    assert_eq!(incomplete, None);
    let mut findings = Vec::new();
    yaml_images::append_images(&doc, ".github/workflows/ci.yml", &mut findings);
    let unanalyzable: Vec<_> = findings
        .iter()
        .filter(|finding| finding.target.as_deref() == Some("unanalyzable"))
        .collect();
    assert_eq!(unanalyzable.len(), 1);
    assert!(unanalyzable[0]
        .message
        .contains("YAML image traversal exceeded its budget"));
    assert!(findings.iter().any(|finding| finding.message.contains("redis:7")));
    assert!(findings.iter().any(|finding| finding.message.contains("memcached:1")));
    assert!(findings.iter().any(|finding| finding.message.contains("alpine:3")));
    assert!(findings.iter().any(|finding| finding.message.contains("postgres:17")));
    assert!(!findings.iter().any(|finding| finding.message.contains("skipped:1")));
    let image_findings = findings.len() - unanalyzable.len() - 4;
    assert!(
        (20..40).contains(&image_findings),
        "got {image_findings}"
    );
}

#[test]
fn wide_alias_step_mapping_charges_field_scan_budget() {
    let mut source = String::from("x-defs:\n  wide: &wide\n    uses: docker://alpine@sha256:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef\n");
    for i in 0..400 {
        source.push_str(&format!("    k{i}: v{i}\n"));
    }
    source.push_str("  leaf: &leaf\n    - *wide\n    - *wide\n  mid: &mid\n    - parallel: *leaf\n    - parallel: *leaf\njobs:\n  build:\n    steps:\n");
    for _ in 0..100 {
        source.push_str("      - parallel: *mid\n");
    }
    let (doc, incomplete) = Document::parse_with_comments(&source);
    assert_eq!(incomplete, None);
    let mut findings = Vec::new();
    yaml_images::append_images(&doc, ".github/workflows/ci.yml", &mut findings);
    assert_eq!(findings.len(), 1);
    assert_eq!(findings[0].target.as_deref(), Some("unanalyzable"));
    assert!(findings[0]
        .message
        .contains("YAML image traversal exceeded its budget"));
}

#[test]
fn value_level_uses_alias_charges_alias_finding_byte_budget() {
    let huge_image = format!("docker://example.com/{}:latest", "a".repeat(40_000));
    let mut source = format!("x-defs:\n  img: &img {huge_image}\njobs:\n  build:\n    steps:\n");
    for _ in 0..40 {
        source.push_str("      - uses: *img\n");
    }
    let (doc, incomplete) = Document::parse_with_comments(&source);
    assert_eq!(incomplete, None);
    let mut findings = Vec::new();
    yaml_images::append_images(&doc, ".github/workflows/ci.yml", &mut findings);
    let unanalyzable: Vec<_> = findings
        .iter()
        .filter(|finding| finding.target.as_deref() == Some("unanalyzable"))
        .collect();
    assert_eq!(unanalyzable.len(), 1);
    let image_findings = findings.len() - unanalyzable.len();
    assert!(
        (20..40).contains(&image_findings),
        "got {image_findings}"
    );
}

#[test]
fn fallback_helpers_cover_block_headers_and_quoted_trailing_comments() {
    assert!(fallback::is_yaml_syntax_token("|2"));
    assert!(fallback::is_yaml_syntax_token(">-2"));
    assert!(!fallback::is_yaml_syntax_token("|bad"));
    assert_eq!(
        fallback::trailing_comment("uses: \"a\\\" # b\" # comment", None),
        Some("# comment")
    );
    assert_eq!(
        fallback::trailing_comment("uses: 'a'' # b' # comment", None),
        Some("# comment")
    );
    assert_eq!(
        fallback::trailing_comment("still '' in quote' # after", Some('\'')),
        Some("# after")
    );
}
