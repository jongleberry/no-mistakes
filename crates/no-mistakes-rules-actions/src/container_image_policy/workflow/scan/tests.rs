pub(super) use super::super::test_support::scan_document;
pub(super) use super::*;
pub(super) use crate::container_image_policy::tests::compiled;
pub(super) use crate::yaml_document::Document;
pub(super) use crate::yaml_images::MAX_ALIAS_FINDING_BYTES;
use no_mistakes_rule_kernel::allow_usage::{AllowUsage, AuditContext};
use no_mistakes_rule_kernel::file_diagnostics::Unanalyzable;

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
        None,
    );
    assert_eq!(diagnostics.advisories.len(), 2);
    assert_eq!(diagnostics.advisories[0].line, 4);
    assert_eq!(diagnostics.advisories[1].line, 6);
    assert_eq!(diagnostics.findings.len(), 1);
    assert_eq!(diagnostics.findings[0].line, 10);
    assert_eq!(diagnostics.findings[0].target.as_deref(), Some("redis:7"));
}

#[test]
fn distinct_alias_advisories_report_the_budget_warning_once() {
    use no_mistakes_rule_kernel::disable_comments::DirectiveSource;
    use std::fmt::Write;

    let text = "a".repeat(MAX_ALIAS_FINDING_BYTES / 2);
    let mut source = String::new();
    for index in 0..4 {
        writeln!(
            source,
            "x-image-{index}: &image{index} ${{{{ matrix.image{index}.{text} }}}}"
        )
        .unwrap();
    }
    source.push_str("jobs:\n");
    for index in 0..4 {
        writeln!(source, "  job-{index}:\n    container: *image{index}").unwrap();
    }
    source.push_str("  suppressed-later:\n    container: *image1 # no-mistakes-disable-line container-image-policy: fixture\n");
    let (doc, incomplete) = Document::parse_with_comments(&source);
    assert_eq!(incomplete, None);

    let suppression = DirectiveSource(source.as_str());
    let mut diagnostics = AnalysisDiagnostics::default();
    scan_document(
        &doc,
        0,
        ".github/workflows/ci.yml",
        &compiled(&["ghcr.io/acme/"], false),
        Unanalyzable::Advise,
        &mut diagnostics,
        Some(&suppression),
    );

    let budget_warnings = diagnostics
        .advisories
        .iter()
        .filter(|finding| {
            finding
                .message
                .contains("YAML image advisories exceeded their byte budget")
        })
        .count();
    assert_eq!(budget_warnings, 1, "{:?}", diagnostics.advisories);
    assert!(
        diagnostics.advisories.iter().any(|finding| {
            finding.line == source.lines().count() && finding.message.contains("matrix.image1")
        }),
        "{:?}",
        diagnostics.advisories
    );
}

#[test]
fn aliased_jobs_skip_malformed_shapes_and_continue_scanning_images() {
    let source = concat!(
        "x-jobs: &job-list\n",
        "  scalar-job: invalid\n",
        "  invalid-container:\n",
        "    container: [redis:7]\n",
        "  invalid-service:\n",
        "    services:\n",
        "      database:\n",
        "        image: [redis:7]\n",
        "  later:\n",
        "    services:\n",
        "      database: redis:7\n",
        "    steps:\n",
        "      - uses: docker://redis:7\n",
        "jobs: *job-list\n",
    );
    let (doc, incomplete) = Document::parse_with_comments(source);
    assert_eq!(incomplete, None);

    let mut workflow = AnalysisDiagnostics::default();
    let options = compiled(&["ghcr.io/acme/"], false);
    scan_document(
        &doc,
        0,
        ".github/workflows/ci.yml",
        &options,
        Unanalyzable::Advise,
        &mut workflow,
        None,
    );
    assert_eq!(workflow.advisories.len(), 2, "{:?}", workflow.advisories);
    assert!(
        workflow
            .findings
            .iter()
            .filter(|finding| finding.target.as_deref() == Some("redis:7"))
            .count()
            >= 2
    );

    let action_source = concat!(
        "runs:\n",
        "  using: composite\n",
        "  steps:\n",
        "    - uses: docker://redis:7\n",
        "    - uses: docker://ghcr.io/acme/worker:1\n",
    );
    let (doc, incomplete) = Document::parse_with_comments(action_source);
    assert_eq!(incomplete, None);
    let mut action = AnalysisDiagnostics::default();
    scan_document(
        &doc,
        0,
        ".github/actions/build/action.yml",
        &options,
        Unanalyzable::Advise,
        &mut action,
        None,
    );
    assert_eq!(action.findings.len(), 1, "{:?}", action.findings);
    assert_eq!(action.findings[0].target.as_deref(), Some("redis:7"));
}

#[test]
fn unsupported_yaml_collections_leave_following_documents_and_jobs_visible() {
    let workflow = concat!(
        "jobs: []\n",
        "---\n",
        "jobs:\n",
        "  invalid:\n",
        "    services: disabled\n",
        "    steps: true\n",
        "  valid:\n",
        "    services:\n",
        "      disabled: null\n",
        "      enabled:\n",
        "        image: redis:7\n",
    );
    let options = compiled(&["ghcr.io/acme/"], false);
    for (source, rel, image) in [
        (workflow, ".github/workflows/ci.yml", "redis:7"),
        (
            "runs: {steps: true}\n---\nruns: {steps: [{uses: 'docker://busybox:1'}]}\n",
            ".github/actions/build/action.yml",
            "busybox:1",
        ),
    ] {
        let (doc, incomplete) = Document::parse_with_comments(source);
        assert_eq!(incomplete, None);
        let mut diagnostics = AnalysisDiagnostics::default();
        scan_document(
            &doc,
            0,
            rel,
            &options,
            Unanalyzable::Report,
            &mut diagnostics,
            None,
        );
        assert_eq!(diagnostics.findings.len(), 1, "{:?}", diagnostics.findings);
        assert_eq!(diagnostics.findings[0].target.as_deref(), Some(image));
    }
}

#[test]
fn budget_truncated_scans_report_incomplete() {
    use std::fmt::Write;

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
    let mut diagnostics = AnalysisDiagnostics::default();
    let complete = scan_document(
        &doc,
        0,
        ".github/workflows/ci.yml",
        &compiled(&["ghcr.io/acme/"], false),
        Unanalyzable::Advise,
        &mut diagnostics,
        None,
    );
    assert!(
        !complete,
        "traversal-budget truncation must not prove coverage"
    );

    let plain = "jobs:\n  check:\n    container: redis:7\n";
    let (doc, incomplete) = Document::parse_with_comments(plain);
    assert_eq!(incomplete, None);
    let mut diagnostics = AnalysisDiagnostics::default();
    let complete = scan_document(
        &doc,
        0,
        ".github/workflows/ci.yml",
        &compiled(&["ghcr.io/acme/"], false),
        Unanalyzable::Advise,
        &mut diagnostics,
        None,
    );
    assert!(complete, "a fully scanned document proves coverage");
}

#[test]
fn rootless_allowed_expression_marks_the_exception_used() {
    let expression = "${{ matrix.approved }}";
    let item = crate::yaml_images::YamlImageRef {
        root_index: 0,
        resolved_id: 0,
        part: 0,
        line: 7,
        key: crate::yaml_images::BUILDX_ROOTLESS,
        image: Some(expression),
        aliased: false,
    };
    let usage = AllowUsage::new(1);
    let mut diagnostics = AnalysisDiagnostics::default();
    super::super::image::evaluate_workflow_image(
        ".github/workflows/ci.yml",
        &item,
        &compiled(&["ghcr.io/acme/"], false),
        &mut diagnostics,
        AuditContext::new(Unanalyzable::Report, None, Some(&usage)),
    );
    assert_eq!(diagnostics.findings.len(), 0, "{:?}", diagnostics.findings);
    assert_eq!(usage.unused().next(), None);
}

#[test]
fn rootless_invalid_literal_is_unanalyzable() {
    let item = crate::yaml_images::YamlImageRef {
        root_index: 0,
        resolved_id: 0,
        part: 0,
        line: 7,
        key: crate::yaml_images::BUILDX_ROOTLESS,
        image: Some("yes"),
        aliased: false,
    };
    let mut diagnostics = AnalysisDiagnostics::default();
    super::super::image::evaluate_workflow_image(
        ".github/workflows/ci.yml",
        &item,
        &compiled(&["ghcr.io/acme/"], false),
        &mut diagnostics,
        AuditContext::new(Unanalyzable::Report, None, None),
    );
    assert_eq!(diagnostics.findings.len(), 1, "{:?}", diagnostics.findings);
    assert!(diagnostics.findings[0]
        .message
        .contains("cannot parse as a boolean"));
}
