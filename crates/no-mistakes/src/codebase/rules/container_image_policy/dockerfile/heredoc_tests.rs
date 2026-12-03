use super::tests::scan_fixture;

#[test]
fn copy_heredoc_strips_only_tabs_from_its_terminator() {
    let diagnostics = scan_fixture("Dockerfile.heredoc-tabs", &["ghcr.io/acme/"], false);
    assert!(
        diagnostics.advisories.is_empty(),
        "{:?}",
        diagnostics.advisories
    );
    assert_eq!(diagnostics.findings.len(), 1, "{:?}", diagnostics.findings);
    assert_eq!(diagnostics.findings[0].line, 6);
    assert_eq!(
        diagnostics.findings[0].target.as_deref(),
        Some("alpine:3.22")
    );
}
