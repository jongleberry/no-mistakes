pub(super) use super::super::{tests::compiled, RULE_ID};
pub(super) use super::test_support::scan_dockerfile_source;
pub(super) use super::*;

pub(super) fn scan_fixture(
    file: &str,
    allowed: &[&str],
    require_digest: bool,
) -> AnalysisDiagnostics {
    let path = crate::rules::tests::rule_fixture_root(RULE_ID)
        .join("dockerfile-review")
        .join(file);
    let source = std::fs::read_to_string(path).unwrap();
    let mut diagnostics = AnalysisDiagnostics::default();
    scan_dockerfile_source(
        file,
        &source,
        &compiled(allowed, require_digest),
        Unanalyzable::Advise,
        &mut diagnostics,
    );
    diagnostics
}

#[test]
fn checks_copy_literals_and_defers_unresolved_sources() {
    let diagnostics = scan_fixture("Dockerfile.copy-sources", &["ghcr.io/acme/"], false);
    let lines = |findings: &[no_mistakes_rule_kernel::finding::RuleFinding]| {
        findings
            .iter()
            .map(|finding| finding.line)
            .collect::<Vec<_>>()
    };
    assert_eq!(
        lines(&diagnostics.findings),
        [4, 6],
        "{:?}",
        diagnostics.findings
    );
    assert_eq!(
        lines(&diagnostics.advisories),
        [5, 9],
        "{:?}",
        diagnostics.advisories
    );
}

#[test]
fn nested_expansion_cannot_approve_another_image() {
    let diagnostics = scan_fixture("Dockerfile.nested", &["ghcr.io/acme/"], false);
    assert_eq!(
        diagnostics.advisories.len(),
        1,
        "{:?}",
        diagnostics.advisories
    );
    assert_eq!(diagnostics.advisories[0].line, 2);
    assert!(diagnostics.advisories[0]
        .message
        .contains("unresolved build argument"));
}

#[test]
fn reports_external_frontend_even_when_both_images_comply() {
    let diagnostics = scan_fixture("Dockerfile.frontend", &["ghcr.io/acme/"], true);
    assert!(
        diagnostics.findings.is_empty(),
        "{:?}",
        diagnostics.findings
    );
    assert_eq!(
        diagnostics.advisories.len(),
        1,
        "{:?}",
        diagnostics.advisories
    );
    assert_eq!(diagnostics.advisories[0].line, 1);
    assert!(diagnostics.advisories[0]
        .message
        .contains("external frontend"));

    let diagnostics = scan_fixture("Dockerfile.frontend", &["ghcr.io/acme/base"], true);
    assert_eq!(diagnostics.findings.len(), 1, "{:?}", diagnostics.findings);
    assert_eq!(diagnostics.findings[0].line, 1);
    assert!(diagnostics.findings[0].message.contains("frontend"));
}

#[test]
fn recognizes_active_frontend_forms_and_stops_at_a_comment() {
    let opts = compiled(&["ghcr.io"], false);
    for (source, line) in [
        ("#!custom\n// syntax=ghcr.io/acme/frontend\n", 2),
        (r#"{"syntax":"ghcr.io/acme/frontend"}"#, 1),
        (
            "# escape=\\\n# syntax=ghcr.io/acme/frontend option\nFROM scratch\n",
            2,
        ),
    ] {
        let mut diagnostics = AnalysisDiagnostics::default();
        scan_dockerfile_source(
            "Dockerfile",
            source,
            &opts,
            Unanalyzable::Advise,
            &mut diagnostics,
        );
        assert!(
            diagnostics.findings.is_empty(),
            "{:?}",
            diagnostics.findings
        );
        assert!(
            diagnostics
                .advisories
                .iter()
                .any(|item| item.line == line && item.message.contains("external frontend")),
            "{:?}",
            diagnostics.advisories
        );
    }
    let mut diagnostics = AnalysisDiagnostics::default();
    scan_dockerfile_source(
        "Dockerfile",
        "# comment\r\n# syntax=external.example/frontend\r\n# escape=`\r\nFROM scratch",
        &opts,
        Unanalyzable::Advise,
        &mut diagnostics,
    );
    assert!(
        diagnostics.advisories.is_empty(),
        "{:?}",
        diagnostics.advisories
    );
    assert!(
        diagnostics.findings.is_empty(),
        "{:?}",
        diagnostics.findings
    );
}

#[test]
fn docker_hub_repository_prefix_matches_both_official_image_spellings() {
    let allowed = ["docker.io/alpine".into()];
    for reference in [
        "alpine:3.20",
        "docker.io/alpine:3.20",
        "docker.io/library/alpine:3.20",
        "docker.io/alpine/custom:1",
    ] {
        assert!(
            super::super::policy::registry_allowed(reference, &allowed),
            "{reference}"
        );
    }
    assert!(!super::super::policy::registry_allowed(
        "docker.io/alpine-extra:1",
        &allowed
    ));
}

#[test]
fn expanded_image_findings_are_bounded_per_dockerfile() {
    let image = "a".repeat(40_000);
    let source = format!(
        "ARG IMAGE=registry.example/{image}:1\n{}",
        "FROM $IMAGE\n".repeat(21)
    );
    let mut diagnostics = AnalysisDiagnostics::default();
    scan_dockerfile_source(
        "Dockerfile",
        &source,
        &compiled(&["ghcr.io/acme"], false),
        Unanalyzable::Advise,
        &mut diagnostics,
    );
    let last = diagnostics
        .findings
        .last()
        .expect("the disallowed image must be reported");
    assert_eq!(last.target.as_deref(), Some("unanalyzable"));
    assert!(
        last.line < 22,
        "the byte budget must bound retained diagnostics"
    );
    assert!(
        super::super::policy::diagnostic_bytes(&diagnostics.findings)
            <= super::super::dockerfile_budget::MAX_DIAGNOSTIC_BYTES
    );
}

#[test]
fn byte_budget_truncation_reports_incomplete() {
    let mut source = String::new();
    for _ in 0..20_000 {
        source.push_str("FROM evil.example.com/image:latest\n");
    }
    let document = DockerfileDocument::parse(source.as_str().into());
    let mut diagnostics = AnalysisDiagnostics::default();
    let complete = scan_document(
        "Dockerfile",
        &document,
        &compiled(&["ghcr.io/acme/"], false),
        &mut diagnostics,
        None,
        no_mistakes_rule_kernel::allow_usage::AuditContext::new(Unanalyzable::Report, None, None),
    );
    assert!(!complete, "a budget-truncated walk must not prove coverage");
    assert!(diagnostics
        .advisories
        .iter()
        .chain(&diagnostics.findings)
        .any(|finding| finding.message.contains("byte budget")));

    let document = DockerfileDocument::parse("FROM ghcr.io/acme/api:1\n".into());
    let mut diagnostics = AnalysisDiagnostics::default();
    let complete = scan_document(
        "Dockerfile",
        &document,
        &compiled(&["ghcr.io/acme/"], false),
        &mut diagnostics,
        None,
        no_mistakes_rule_kernel::allow_usage::AuditContext::new(Unanalyzable::Report, None, None),
    );
    assert!(complete, "a fully walked Dockerfile proves coverage");
}
