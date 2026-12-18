use super::*;
use no_mistakes_rule_kernel::file_diagnostics::Unanalyzable;
use tests::*;

#[test]
fn suppressed_alias_findings_do_not_hide_a_later_job() {
    use no_mistakes_rule_kernel::disable_comments::DirectiveSource;
    use no_mistakes_rule_kernel::suppression::retain_unsuppressed_with_index;

    let image = "a".repeat(40_000);
    let steps = format!("  - uses: docker://registry.example/{image}:1\n").repeat(40);
    let source = format!(
        "x-steps: &steps\n{steps}jobs:\n  ignored:\n    steps: *steps # no-mistakes-disable-line container-image-policy: fixture\n  also-ignored:\n    steps: *steps # no-mistakes-disable-line container-image-policy: second fixture\n  kept:\n    container: redis:7\n"
    );
    let (doc, incomplete) = Document::parse_with_comments(&source);
    assert_eq!(incomplete, None);
    let index = DirectiveSource(source.as_str());
    let mut diagnostics = AnalysisDiagnostics::default();
    scan_document(
        &doc,
        0,
        ".github/workflows/ci.yml",
        &compiled(&["ghcr.io/acme/"], false),
        Unanalyzable::Advise,
        &mut diagnostics,
        Some(&index),
    );
    assert!(diagnostics.advisories.is_empty());
    assert!(
        diagnostics.findings.len() > 1,
        "retain suppressed rows for accounting within the cap"
    );
    assert_eq!(
        diagnostics
            .findings
            .iter()
            .filter(|finding| finding.line == 46)
            .count(),
        1
    );
    retain_unsuppressed_with_index(&mut diagnostics.findings, &index);
    assert_eq!(diagnostics.findings.len(), 1);
    assert_eq!(diagnostics.findings[0].target.as_deref(), Some("redis:7"));
}

#[test]
fn parallel_step_aliases_stop_cycles_and_bound_nesting() {
    use std::fmt::Write;

    let mut cyclic = AnalysisDiagnostics::default();
    let source = concat!(
        "x-loop: &loop\n  - parallel: *loop\n",
        "jobs:\n  check:\n    steps:\n",
        "      - parallel: *loop\n",
        "      - parallel: invalid\n",
        "      - uses: docker://registry.example/check:1\n",
    );
    let (doc, incomplete) = Document::parse_with_comments(source);
    assert_eq!(incomplete, None);
    let options = compiled(&["ghcr.io/acme/"], false);
    scan_document(
        &doc,
        0,
        ".github/workflows/ci.yml",
        &options,
        Unanalyzable::Report,
        &mut cyclic,
        None,
    );
    assert_eq!(cyclic.findings.len(), 1, "{:?}", cyclic.findings);
    assert_eq!(
        cyclic.findings[0].target.as_deref(),
        Some("registry.example/check:1")
    );

    let mut nested = String::from("x-step-0: &step0\n  - uses: docker://ghcr.io/acme/check:1\n");
    for depth in 1..=257 {
        writeln!(
            nested,
            "x-step-{depth}: &step{depth}\n  - parallel: *step{}",
            depth - 1
        )
        .unwrap();
    }
    nested.push_str("jobs:\n  check:\n    steps:\n      - parallel: *step257\n");
    let (doc, incomplete) = Document::parse_with_comments(&nested);
    assert_eq!(incomplete, None);
    let mut bounded = AnalysisDiagnostics::default();
    scan_document(
        &doc,
        0,
        ".github/workflows/ci.yml",
        &options,
        Unanalyzable::Advise,
        &mut bounded,
        None,
    );
    assert!(bounded.findings.is_empty());
    assert_eq!(bounded.advisories.len(), 1);
    assert!(bounded.advisories[0].message.contains("traversal exceeded"));
}

#[test]
fn oversized_aliased_registry_violation_stays_blocking() {
    use crate::container_image_policy::RULE_ID;
    use no_mistakes_rule_kernel::disable_comments::DirectiveSource;
    use no_mistakes_rule_kernel::suppression::retain_unsuppressed_with_index;

    let root = crate::rules::tests::rule_fixture_root(RULE_ID).join("alias-finding-budget");
    let rel = ".github/workflows/ci.yml";
    let source = std::fs::read_to_string(root.join(rel)).unwrap();
    let (doc, incomplete) = Document::parse_with_comments(&source);
    assert_eq!(incomplete, None);
    let suppression = DirectiveSource(&*source);
    let domain = "r".repeat(45);
    let allowed: Vec<_> = (0..=MAX_ALIAS_FINDING_BYTES / 64)
        .map(|index| format!("candidate-{index:05}.{domain}.example"))
        .collect();
    let allowed_refs: Vec<_> = allowed.iter().map(String::as_str).collect();
    let opts = compiled(&allowed_refs, false);

    for policy in [Unanalyzable::Advise, Unanalyzable::Ignore] {
        let mut diagnostics = AnalysisDiagnostics::default();
        scan_document(
            &doc,
            0,
            rel,
            &opts,
            policy,
            &mut diagnostics,
            Some(&suppression),
        );
        retain_unsuppressed_with_index(&mut diagnostics.findings, &suppression);
        assert_eq!(diagnostics.findings.len(), 1);
        assert_eq!(diagnostics.findings[0].line, 4);
        assert!(diagnostics.findings[0]
            .message
            .contains("YAML image findings exceeded their byte budget"));
        assert!(diagnostics.findings[0].message.len() < 256);
        assert!(diagnostics.advisories.is_empty());
    }
}
