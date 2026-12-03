use super::super::{tests::compiled, RULE_ID};
use super::{scan_dockerfile_source, AnalysisDiagnostics, Unanalyzable};

#[test]
fn copy_heredoc_queue_restores_markers_and_strips_only_tabs() {
    let file = "Dockerfile.heredoc-tabs";
    let path = crate::test_support::rule_fixture_root(RULE_ID)
        .join("dockerfile-review")
        .join(file);
    let source = std::fs::read_to_string(path).unwrap();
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
    assert_eq!(diagnostics.findings[0].line, 8);
    assert_eq!(
        diagnostics.findings[0].target.as_deref(),
        Some("alpine:3.22")
    );
}
