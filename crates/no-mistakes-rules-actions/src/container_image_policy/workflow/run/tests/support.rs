// no-mistakes-disable-file test-correspondence: child module of workflow/run/tests.rs
use super::super::{scan_document_runs, ScanInput};
use crate::container_image_policy::tests::compiled;
use crate::yaml_document::Document;
use no_mistakes_rule_kernel::allow_usage::AuditContext;
use no_mistakes_rule_kernel::file_diagnostics::{AnalysisDiagnostics, Unanalyzable};

pub(super) fn scan(source: &str) -> AnalysisDiagnostics {
    scan_kind(source, false)
}

pub(super) fn scan_kind(source: &str, action: bool) -> AnalysisDiagnostics {
    let (document, incomplete) = Document::parse_with_comments(source);
    assert_eq!(incomplete, None);
    let mut diagnostics = AnalysisDiagnostics::default();
    scan_document_runs(
        ScanInput {
            document: &document,
            source,
            rel: ".github/workflows/ci.yml",
            opts: &compiled(&["ghcr.io/acme/"], false),
            audit: AuditContext::new(Unanalyzable::Report, None, None),
        },
        0,
        action,
        &mut diagnostics,
    );
    diagnostics
}

pub(super) fn workflow(script: &str) -> String {
    format!("on: push\njobs:\n  test:\n    steps:\n      - run: |\n{script}")
}

pub(super) fn indented(script: &str) -> String {
    script
        .lines()
        .map(|line| format!("          {line}\n"))
        .collect()
}
