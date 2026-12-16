use super::*;
use tests::*;
#[test]
fn syntax_error_points_to_the_first_broken_instruction_after_valid_lines() {
    let mut diagnostics = AnalysisDiagnostics::default();
    scan_dockerfile_source(
        "Dockerfile",
        "FROM scratch\nRUN echo ok\nUNKNOWN fail\n",
        &compiled(&["ghcr.io"], false),
        Unanalyzable::Advise,
        &mut diagnostics,
    );
    assert_eq!(
        diagnostics.advisories.len(),
        1,
        "{:?}",
        diagnostics.advisories
    );
    assert_eq!(diagnostics.advisories[0].line, 3);
    assert!(diagnostics.advisories[0].message.contains("syntax errors"));
}

#[test]
fn oversized_literal_copy_source_reports_a_single_uncertainty() {
    use crate::container_image_policy::dockerfile_expand::MAX_EXPANDED_BYTES;

    let source = format!(
        "FROM scratch\nCOPY --from=example.invalid/{} /in /out\nFROM scratch\n",
        "a".repeat(MAX_EXPANDED_BYTES)
    );
    let mut diagnostics = AnalysisDiagnostics::default();
    scan_dockerfile_source(
        "Dockerfile",
        &source,
        &compiled(&["ghcr.io"], false),
        Unanalyzable::Advise,
        &mut diagnostics,
    );
    assert!(diagnostics.findings.is_empty());
    assert_eq!(
        diagnostics.advisories.len(),
        1,
        "{:?}",
        diagnostics.advisories
    );
    assert_eq!(diagnostics.advisories[0].line, 2);
    assert!(diagnostics.advisories[0]
        .message
        .contains("image decoding exceeded"));
}

#[test]
fn oversized_literal_from_keeps_later_copy_findings() {
    use crate::container_image_policy::dockerfile_expand::MAX_EXPANDED_BYTES;

    let image = "a".repeat(MAX_EXPANDED_BYTES);
    let source = format!(
        "FROM external.example/{image}:1\nCOPY --from=external.example/tool:1 /tool /tool\n"
    );
    let mut diagnostics = AnalysisDiagnostics::default();
    scan_dockerfile_source(
        "Dockerfile",
        &source,
        &compiled(&["ghcr.io"], false),
        Unanalyzable::Advise,
        &mut diagnostics,
    );
    assert_eq!(
        diagnostics.advisories.len(),
        1,
        "{:?}",
        diagnostics.advisories
    );
    assert!(diagnostics.advisories[0]
        .message
        .contains("`FROM` image expansion exceeded"));
    assert_eq!(diagnostics.findings.len(), 1, "{:?}", diagnostics.findings);
    assert_eq!(
        diagnostics.findings[0].target.as_deref(),
        Some("external.example/tool:1")
    );
}

#[test]
fn buildkit_directive_whitespace_controls_frontend_selection() {
    let active = scan_fixture("Dockerfile.frontend-spaced", &["ghcr.io"], true);
    assert_eq!(active.findings.len(), 2, "{:?}", active.findings);
    assert!(active.findings.iter().all(|finding| finding.line == 2));
    assert_eq!(active.advisories.len(), 1, "{:?}", active.advisories);
    assert_eq!(active.advisories[0].line, 2);

    let inactive = scan_fixture("Dockerfile.frontend-comment", &["ghcr.io"], true);
    assert!(inactive.findings.is_empty(), "{:?}", inactive.findings);
    assert!(inactive.advisories.is_empty(), "{:?}", inactive.advisories);
}

#[test]
fn embedded_quotes_resolve_to_the_same_image_as_a_plain_word() {
    let diagnostics = scan_fixture("Dockerfile.from-quotes", &["ghcr.io/acme/tool"], false);
    assert!(
        diagnostics.findings.is_empty(),
        "{:?}",
        diagnostics.findings
    );
    assert!(
        diagnostics.advisories.is_empty(),
        "{:?}",
        diagnostics.advisories
    );
}

#[test]
fn stage_local_arg_expansion_does_not_interrupt_later_from_checks() {
    let diagnostics = scan_fixture("Dockerfile.stage-args", &["ghcr.io"], false);
    assert!(
        diagnostics.advisories.is_empty(),
        "{:?}",
        diagnostics.advisories
    );
    assert_eq!(diagnostics.findings.len(), 1, "{:?}", diagnostics.findings);
    assert_eq!(
        diagnostics.findings[0].target.as_deref(),
        Some("external.example/image:1")
    );
}

#[test]
fn exhausted_arg_budget_still_checks_later_literal_images() {
    let diagnostics = scan_fixture("Dockerfile.arg-budget", &["ghcr.io/acme"], false);
    let findings: Vec<_> = diagnostics
        .findings
        .iter()
        .map(|f| (f.line, f.target.as_deref()))
        .collect();
    assert_eq!(
        findings,
        [
            (17, Some("external.example/base:1")),
            (18, Some("external.example/tool:1"))
        ]
    );
    let advisories: Vec<_> = diagnostics
        .advisories
        .iter()
        .map(|item| item.line)
        .collect();
    assert_eq!(advisories, [14, 16], "{:?}", diagnostics.advisories);
}

#[test]
fn quoted_modifier_resolves_and_escaped_brace_stays_unresolved() {
    let opts = compiled(&["ghcr.io/acme"], false);
    for (src, exp_adv, exp_tgt) in [
        (
            "ARG L=\"${M:+'}'}\"\nFROM ${L:-alpine:3.22}\n",
            &[][..],
            Some("alpine:3.22"),
        ),
        (
            "ARG L=\"${M:+\\}x}\"\nFROM ghcr.io/acme/a:${L:-s}\n",
            &[2][..],
            None,
        ),
    ] {
        let mut d = AnalysisDiagnostics::default();
        scan_dockerfile_source("Dockerfile", src, &opts, Unanalyzable::Advise, &mut d);
        let adv: Vec<_> = d.advisories.iter().map(|a| a.line).collect();
        assert_eq!(adv, exp_adv, "{:?}", d.advisories);
        assert_eq!(
            d.findings.first().and_then(|f| f.target.as_deref()),
            exp_tgt
        );
    }
}
