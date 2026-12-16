use super::dockerfile::test_support::scan_dockerfile_source;
use super::tests::compiled;
use super::RULE_ID;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::file_diagnostics::Unanalyzable;

fn scan_gap_fixture(file: &str, require_digest: bool) -> AnalysisDiagnostics {
    let path = crate::rules::tests::rule_fixture_root(RULE_ID)
        .join("containerfile-gaps")
        .join(file);
    let source = std::fs::read_to_string(path).unwrap();
    let mut diagnostics = AnalysisDiagnostics::default();
    scan_dockerfile_source(
        file,
        &source,
        &compiled(&["ghcr.io/acme/"], require_digest),
        Unanalyzable::Advise,
        &mut diagnostics,
    );
    diagnostics
}

#[test]
fn issue_5859_bare_boolean_copy_link_flag() {
    let ok = scan_gap_fixture("Dockerfile.copy-link-ok", true);
    assert!(ok.advisories.is_empty(), "{:?}", ok.advisories);
    assert!(ok.findings.is_empty(), "{:?}", ok.findings);

    let bad = scan_gap_fixture("Dockerfile.copy-link-from", false);
    assert!(bad.advisories.is_empty(), "{:?}", bad.advisories);
    assert_eq!(bad.findings.len(), 1, "{:?}", bad.findings);
    assert_eq!(bad.findings[0].line, 2);
    assert_eq!(
        bad.findings[0].target.as_deref(),
        Some("external.example/tool:1")
    );
}

#[test]
fn issue_5860_empty_arg_default_preserves_empty_vs_unset() {
    let d = scan_gap_fixture("Dockerfile.empty-arg", false);
    assert!(d.advisories.is_empty(), "{:?}", d.advisories);
    let got: Vec<_> = d
        .findings
        .iter()
        .map(|f| (f.line, f.target.as_deref()))
        .collect();
    assert_eq!(
        got,
        [
            (2, Some("external.example/app:stable")),
            (5, Some("external.example/from-unset:1")),
        ],
        "{:?}",
        d.findings
    );
}

#[test]
fn issue_5861_quoted_heredoc_like_arg_does_not_open_heredoc() {
    let d = scan_gap_fixture("Dockerfile.quoted-heredoc-arg", false);
    assert!(d.advisories.is_empty(), "{:?}", d.advisories);
    let got: Vec<_> = d
        .findings
        .iter()
        .map(|f| (f.line, f.target.as_deref()))
        .collect();
    assert_eq!(
        got,
        [
            (3, Some("external.example/app:1")),
            (7, Some("external.example/after:1")),
        ],
        "{:?}",
        d.findings
    );
}

#[test]
fn parameterized_registry_port_expands_build_args() {
    let file = "Dockerfile.param-port";
    let path = crate::rules::tests::rule_fixture_root(RULE_ID)
        .join("containerfile-gaps")
        .join(file);
    let source = std::fs::read_to_string(path).unwrap();
    let mut d = AnalysisDiagnostics::default();
    scan_dockerfile_source(
        file,
        &source,
        &compiled(&["registry.example:5000/allowed"], false),
        Unanalyzable::Advise,
        &mut d,
    );
    let adv: Vec<_> = d
        .advisories
        .iter()
        .map(|a| (a.line, a.target.as_deref()))
        .collect();
    assert_eq!(
        adv,
        [(6, Some("unanalyzable"))],
        "adv={:?} findings={:?}",
        d.advisories,
        d.findings
    );
    let got: Vec<_> = d
        .findings
        .iter()
        .map(|f| (f.line, f.target.as_deref()))
        .collect();
    assert_eq!(
        got,
        [(5, Some("registry.example:5000/denied:3"))],
        "{:?}",
        d.findings
    );
}
