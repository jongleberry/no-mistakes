use crate::queue::{relative_string, Diagnostic, DiagnosticKind, ProjectReport, Severity};
use no_mistakes_ts_facts::syntax_error::split_position;
use std::path::Path;

pub(super) fn warning(root: &Path, path: &Path, error: &str) -> Diagnostic {
    let (position, message) = split_position(error);
    let line = position
        .and_then(|place| place.split_once(':'))
        .and_then(|(line, _)| line.parse().ok())
        .unwrap_or(1);
    Diagnostic {
        file: relative_string(root, path),
        line,
        kind: DiagnosticKind::UnreadSource,
        severity: Severity::Warning,
        message: format!("queue analysis skipped this file due to a {message}"),
    }
}

pub(super) fn append(report: &mut ProjectReport, warnings: Vec<Diagnostic>) {
    if !warnings.is_empty() {
        report.diagnostics.extend(warnings);
        report.diagnostics.sort();
        report.diagnostics.dedup();
    }
}
