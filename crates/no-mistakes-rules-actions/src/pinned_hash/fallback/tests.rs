use super::super::build_patterns;
use super::{append_malformed_uses, is_yaml_syntax_token, trailing_comment};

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
fn fallback_helpers_cover_block_headers_and_quoted_trailing_comments() {
    assert!(is_yaml_syntax_token("|2"));
    assert!(is_yaml_syntax_token(">-2"));
    assert!(!is_yaml_syntax_token("|bad"));
    assert_eq!(
        trailing_comment("uses: \"a\\\" # b\" # comment", None),
        Some("# comment")
    );
    assert_eq!(
        trailing_comment("uses: 'a'' # b' # comment", None),
        Some("# comment")
    );
    assert_eq!(
        trailing_comment("still '' in quote' # after", Some('\'')),
        Some("# after")
    );
}
