use super::{
    build_exclude_globset, build_patterns, check_malformed_yaml, check_parsed_yaml,
    ParsedYamlCheck, RULE_ID,
};
use crate::yaml_document::Document;
use std::path::Path;

#[test]
fn check_parsed_and_malformed_yaml_preserve_diagnostics() {
    assert_eq!(RULE_ID, "github-actions-pinned-hash");
    assert!(build_exclude_globset(&["*.yml".to_string()]).is_match("a.yml"));

    let (uses_re, sha_re, version_re) = build_patterns();
    let patterns = (&uses_re, &sha_re, &version_re);
    let source = "jobs:\n  build:\n    steps:\n      - uses: actions/checkout@v4\n";
    let (doc, incomplete) = Document::parse_with_comments(source);
    let findings = check_parsed_yaml(ParsedYamlCheck {
        path: Path::new(".github/workflows/ci.yml"),
        root: Path::new("."),
        file: ".github/workflows/ci.yml",
        doc: &doc,
        incomplete_line: incomplete,
        recovery: None,
        content: source,
        patterns,
        images: false,
    });
    assert_eq!(findings.len(), 1);
    assert_eq!(findings[0].line, 4);
    assert!(findings[0].message.contains("actions/checkout@v4"));

    let malformed = check_malformed_yaml(
        Path::new(".github/workflows/bad.yml"),
        Path::new("."),
        ".github/workflows/bad.yml",
        "- uses: actions/checkout@v4\njobs: [\n",
        patterns,
        "unexpected EOF",
    );
    assert_eq!(malformed.len(), 2);
    assert!(malformed
        .iter()
        .any(|f| f.target.as_deref() == Some("unanalyzable")));
}

#[test]
fn same_commit_actions_and_workflows_need_no_pin() {
    let source = include_str!("../../fixtures/self-reference/.github/workflows/ci.yml");
    let (doc, incomplete) = Document::parse_with_comments(source);
    let (uses_re, sha_re, version_re) = build_patterns();
    let findings = check_parsed_yaml(ParsedYamlCheck {
        path: Path::new(".github/workflows/ci.yml"),
        root: Path::new("."),
        file: ".github/workflows/ci.yml",
        doc: &doc,
        incomplete_line: incomplete,
        recovery: None,
        content: source,
        patterns: (&uses_re, &sha_re, &version_re),
        images: false,
    });
    assert!(findings.is_empty(), "{findings:?}");
    assert!(!super::yaml_uses::exempt("$/tools/build@main"));
}
