//! Diagnostic formatting and parse-error handling for `no-fresh-idempotency-key-in-retry`.

use super::analyze::{analyze_file, IssueKind};
use super::link::Link;
use super::RULE_ID;
use anyhow::Result;
use no_mistakes_core::codebase::check_outcome::CheckInputFailure;
use no_mistakes_core::codebase::ts_source::{relative_slash_path, SourceStore};
use no_mistakes_core::config::v2::Unanalyzable;
use no_mistakes_rule_kernel::config::rules::entry_message::with_message;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rule_kernel::source_access::reread_source;
use std::path::{Path, PathBuf};

pub(super) fn check_file(
    root: &Path,
    path: &Path,
    link: &Link<'_>,
    sources: &SourceStore,
    custom_message: Option<&str>,
    policy: Unanalyzable,
) -> Result<AnalysisDiagnostics> {
    let rel = relative_slash_path(root, path);
    if let Some(message) = link.is_parse_error(path) {
        if reread_source(sources, path).is_some_and(|source| {
            no_mistakes_core::codebase::ts_source::has_disable_file_comment(&source, RULE_ID)
        }) {
            return Ok(AnalysisDiagnostics::default());
        }
        return Err(CheckInputFailure {
            file: Some(PathBuf::from(rel)),
            property: None,
            message: format!(
                "{message}. Repair the file so {RULE_ID} can verify retry idempotency keys."
            ),
        }
        .into());
    }
    let mut diagnostics = AnalysisDiagnostics::default();
    for issue in analyze_file(link, path) {
        let issue_file = relative_slash_path(root, &issue.file);
        let (is_unanalyzable, default_message) = format_issue(root, &issue.file, issue.kind);
        let finding = RuleFinding {
            rule: RULE_ID.into(),
            file: issue_file,
            line: issue.line,
            message: with_message(custom_message, default_message),
            import: None,
            target: is_unanalyzable.then(|| "unanalyzable".into()),
            causes: Vec::new(),
            uncovered_lines: Vec::new(),
        };
        if is_unanalyzable {
            diagnostics.unanalyzable(policy, finding);
        } else {
            diagnostics.findings.push(finding);
        }
    }
    Ok(diagnostics)
}

fn format_issue(root: &Path, report_file: &Path, kind: IssueKind) -> (bool, String) {
    match kind {
        IssueKind::FreshKeyInRetry {
            producer_label,
            producer_file,
            producer_line,
            sink_kind,
            sink_name,
            sink_call,
            sink_file,
            sink_line,
            retry_label,
            retry_line,
        } => {
            let producer_site = loc(root, report_file, &producer_file, producer_line);
            let sink_site = loc(root, report_file, &sink_file, sink_line);
            let sink_owner = sink_call
                .as_deref()
                .map(|call| format!(" of `{call}`"))
                .unwrap_or_default();
            (
                false,
                format!(
                    "Fresh idempotency key from `{producer_label}` ({producer_site}) flows into {sink_kind} `{sink_name}`{sink_owner} ({sink_site}) inside `{retry_label}` retry callback (line {retry_line}). Retrying after a lost response sends a new key and can create duplicate records. Generate and retain one idempotency key per logical operation before the retry or initialize it once on the draft."
                ),
            )
        }
        IssueKind::UnanalyzableCallback { retry_label } => (
            true,
            format!(
                "Cannot trace the callback passed to `{retry_label}` to a function or arrow body, so idempotency-key reuse across retries cannot be verified. Pass an inline or locally resolved function."
            ),
        ),
        IssueKind::UnanalyzableConditionalKey { key_name, reason } => (
            true,
            format!(
                "Cannot prove whether key `{key_name}` stays stable across retries ({reason}). Capture one key outside the retry callback before sending."
            ),
        ),
        IssueKind::UnanalyzableDynamicKey { sink_kind } => (
            true,
            format!(
                "Fresh value from a configured producer flows into a dynamic {sink_kind} key inside a retry callback. Use a static key name or generate the value before the retry."
            ),
        ),
        IssueKind::UnanalyzableExport(name) => (true,format!("Cannot verify the retry export `{name}` through unresolved or conflicting star exports. Re-export the configured helper explicitly.")),
        IssueKind::UnanalyzableSpread => (
            true,
            "Cannot verify whether an object spread receiving a fresh value inside a retry callback sets a configured idempotency key. Build the payload key outside the retry callback.".into(),
        ),
        IssueKind::UnanalyzableProducerEscape { producer_label } => (
            true,
            format!(
                "Configured producer `{producer_label}` is passed by reference inside a retry callback, so its return value cannot be traced to a key sink. Call it before the retry and pass the retained key."
            ),
        ),
        IssueKind::UnanalyzableDepth => (
            true,
            "Helper call nesting inside the retry callback exceeded the analysis depth limit (4). Inline or flatten the retry helper, or retain the key before calling the retry helper.".into(),
        ),
    }
}

fn loc(root: &Path, report_file: &Path, target_file: &Path, line: usize) -> String {
    if target_file == report_file {
        format!("line {line}")
    } else {
        format!("{}:{line}", relative_slash_path(root, target_file))
    }
}
