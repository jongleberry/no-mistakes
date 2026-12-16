use super::super::{tests::compiled, RULE_ID};
use super::test_support::scan_dockerfile_source;
use super::*;

fn read_review_fixture(file: &str) -> String {
    let path = crate::rules::tests::rule_fixture_root(RULE_ID)
        .join("dockerfile-review")
        .join(file);
    std::fs::read_to_string(path).unwrap()
}

#[test]
fn copy_heredoc_requires_whole_line_and_tab_stripping() {
    let file = "Dockerfile.heredoc-tabs";
    let source = read_review_fixture(file);
    let mut diagnostics = AnalysisDiagnostics::default();
    scan_dockerfile_source(
        file,
        &source,
        &compiled(&["ghcr.io/acme/"], false),
        Unanalyzable::Advise,
        &mut diagnostics,
    );
    assert!(
        diagnostics.advisories.is_empty(),
        "{:?}",
        diagnostics.advisories
    );
    assert_eq!(diagnostics.findings.len(), 1, "{:?}", diagnostics.findings);
    assert_eq!(diagnostics.findings[0].line, 9);
    assert_eq!(
        diagnostics.findings[0].target.as_deref(),
        Some("alpine:3.22")
    );
}

#[test]
fn unicode_heredoc_marker_fails_closed_as_unanalyzable() {
    let file = "Dockerfile.heredoc-unicode";
    let source = read_review_fixture(file);
    let opts = compiled(&["ghcr.io/acme/"], false);
    let mut advised = AnalysisDiagnostics::default();
    scan_dockerfile_source(file, &source, &opts, Unanalyzable::Advise, &mut advised);
    assert!(advised.findings.is_empty(), "{:?}", advised.findings);
    assert_eq!(advised.advisories.len(), 1, "{:?}", advised.advisories);
    assert_eq!(advised.advisories[0].line, 6);
    assert_eq!(
        advised.advisories[0].target.as_deref(),
        Some("unanalyzable")
    );

    let mut failed = AnalysisDiagnostics::default();
    scan_dockerfile_source(file, &source, &opts, Unanalyzable::Report, &mut failed);
    assert_eq!(failed.findings.len(), 1, "{:?}", failed.findings);
    assert_eq!(failed.findings[0].line, 6);
    assert_eq!(failed.findings[0].target.as_deref(), Some("unanalyzable"));
}
