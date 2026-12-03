use super::{scan_document, AnalysisDiagnostics, Document, Unanalyzable, MAX_ALIAS_FINDING_BYTES};
use crate::codebase::rules::container_image_policy::tests::compiled;

#[test]
fn truncating_alias_advisories_still_checks_later_literal_images() {
    let text = "a".repeat(MAX_ALIAS_FINDING_BYTES / 2);
    let source = format!(
        "x-image: &image ${{{{ matrix.{text} }}}}\njobs:\n  first:\n    container: *image\n  second:\n    container: *image\n  third:\n    container: *image\n  last:\n    container: redis:7\n"
    );
    let (doc, incomplete) = Document::parse_with_comments(&source);
    assert_eq!(incomplete, None);
    let mut diagnostics = AnalysisDiagnostics::default();
    scan_document(
        &doc,
        0,
        ".github/workflows/ci.yml",
        &compiled(&["ghcr.io/acme/"], false),
        Unanalyzable::Advise,
        &mut diagnostics,
    );
    assert_eq!(diagnostics.advisories.len(), 2);
    assert_eq!(diagnostics.advisories[0].line, 4);
    assert_eq!(diagnostics.advisories[1].line, 6);
    assert_eq!(diagnostics.findings.len(), 1);
    assert_eq!(diagnostics.findings[0].line, 10);
    assert_eq!(diagnostics.findings[0].target.as_deref(), Some("redis:7"));
}
