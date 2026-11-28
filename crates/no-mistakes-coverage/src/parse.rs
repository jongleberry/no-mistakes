//! Streaming, lossy LCOV parser with record-scoped diagnostics.

mod functions;
mod records;

use crate::merge::merge_file_coverage;
use crate::model::{CoverageReport, ParseDiagnostic, ParseDiagnosticKind, ParsedLcov};
use crate::normalize::{normalize_path, NormalizeOptions};
use records::{apply_data_record, classify_data_record, ActiveRecord};
use std::borrow::Cow;

/// Options controlling LCOV parsing and path normalization.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ParseOptions {
    pub normalize: NormalizeOptions,
}

impl ParseOptions {
    pub fn with_normalize(normalize: NormalizeOptions) -> Self {
        Self { normalize }
    }
}

/// Parses raw LCOV bytes, decoding invalid UTF-8 lossily and keeping errors scoped to their record.
pub fn parse_lcov_bytes(bytes: &[u8], options: &ParseOptions) -> ParsedLcov {
    let mut report = CoverageReport::new();
    let mut diagnostics = Vec::new();
    let mut active: Option<ActiveRecord> = None;
    let mut byte_offset = 0usize;

    for (idx, raw_bytes) in bytes.split(|&b| b == b'\n').enumerate() {
        let line_no = idx + 1;
        let line_start = byte_offset;
        byte_offset += raw_bytes.len() + 1;

        let (raw_line, utf8_err_offset) = match std::str::from_utf8(raw_bytes) {
            Ok(text) => (Cow::Borrowed(text), None),
            Err(err) => (
                String::from_utf8_lossy(raw_bytes),
                Some(line_start + err.valid_up_to()),
            ),
        };

        let line = trim_line_end(&raw_line);
        if line.is_empty() {
            continue;
        }

        if let Some(raw_path) = line.strip_prefix("SF:") {
            commit_record(active.take(), &mut report);
            match normalize_path(raw_path, &options.normalize) {
                Ok(path) => active = Some(ActiveRecord::new(path)),
                Err(err) => {
                    diagnostics.push(ParseDiagnostic {
                        line: line_no,
                        record_path: (!raw_path.is_empty()).then(|| raw_path.to_string()),
                        kind: ParseDiagnosticKind::InvalidPath,
                        message: err.to_string(),
                    });
                    active = Some(ActiveRecord::skipped());
                }
            }
            if let Some(offset) = utf8_err_offset {
                let record_path = active
                    .as_ref()
                    .and_then(|r| r.path.clone())
                    .or_else(|| (!raw_path.is_empty()).then(|| raw_path.to_string()));
                diagnostics.push(utf8_diagnostic(line_no, record_path, offset));
            }
            continue;
        }

        if let Some(offset) = utf8_err_offset {
            push_utf8_diag(&mut diagnostics, line_no, active.as_ref(), offset);
        }

        if line == "end_of_record" {
            commit_record(active.take(), &mut report);
            continue;
        }

        let Some(data_record) = classify_data_record(line) else {
            continue;
        };

        let Some(record) = active.as_mut() else {
            diagnostics.push(ParseDiagnostic {
                line: line_no,
                record_path: None,
                kind: ParseDiagnosticKind::OrphanRecord,
                message: format!("record outside SF..end_of_record: {line}"),
            });
            continue;
        };

        if record.path.is_none() || record.empty_placeholder {
            continue;
        }

        if let Err(reason) = apply_data_record(data_record, record) {
            diagnostics.push(ParseDiagnostic {
                line: line_no,
                record_path: record.path.clone(),
                kind: ParseDiagnosticKind::MalformedLine,
                message: format!("{reason}: {line}"),
            });
        }
    }

    commit_record(active, &mut report);

    ParsedLcov {
        report,
        diagnostics,
    }
}

/// Parses UTF-8 LCOV text into a normalized report plus scoped parse diagnostics.
pub fn parse_lcov_str(text: &str, options: &ParseOptions) -> ParsedLcov {
    parse_lcov_bytes(text.as_bytes(), options)
}

fn push_utf8_diag(
    diagnostics: &mut Vec<ParseDiagnostic>,
    line: usize,
    active: Option<&ActiveRecord>,
    offset: usize,
) {
    let record_path = active.and_then(|r| r.path.clone());
    diagnostics.push(utf8_diagnostic(line, record_path, offset));
}

fn utf8_diagnostic(line: usize, record_path: Option<String>, offset: usize) -> ParseDiagnostic {
    ParseDiagnostic {
        line,
        record_path,
        kind: ParseDiagnosticKind::InvalidUtf8,
        message: format!("invalid UTF-8 sequence decoded lossily at byte {offset}"),
    }
}

fn commit_record(active: Option<ActiveRecord>, report: &mut CoverageReport) {
    let Some(record) = active else {
        return;
    };
    if record.empty_placeholder {
        return;
    }
    let Some(path) = record.path else {
        return;
    };
    let dest = report.files.entry(path).or_default();
    merge_file_coverage(dest, &record.coverage);
}

fn trim_line_end(line: &str) -> &str {
    line.trim_end_matches([' ', '\t', '\r'])
}
