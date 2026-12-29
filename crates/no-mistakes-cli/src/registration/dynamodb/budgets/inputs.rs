use super::RULE_ID;
use anyhow::Result;
use no_mistakes_core::codebase::analysis_session::AnalysisSession;
use no_mistakes_core::codebase::check_outcome::{CheckFailure, CheckInputFailure};
use no_mistakes_core::codebase::rules::analysis_policy::AnalysisDiagnostics;
use no_mistakes_core::codebase::ts_source::{relative_slash_path, SourceStore};
use no_mistakes_dynamodb_engine::budgets::model::DynamoMetricsInput;
use no_mistakes_dynamodb_engine::budgets::sanitize::parse_sanitized_metrics;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::PathBuf;

pub(super) fn load_metrics_inputs(
    root: &Path,
    candidate_paths: &[PathBuf],
    sources: &SourceStore,
    session: Option<&AnalysisSession>,
    unanalyzable: no_mistakes_core::config::v2::Unanalyzable,
) -> Result<(Vec<(String, DynamoMetricsInput)>, AnalysisDiagnostics)> {
    let mut inputs = Vec::new();
    let mut diagnostics = AnalysisDiagnostics::default();
    for path in candidate_paths {
        let rel = relative_slash_path(root, path);
        let raw = match sources.read_source_path(path) {
            Ok(raw) => raw,
            Err(error) => {
                record_missing_input(&rel, &error, session)?;
                continue;
            }
        };
        match parse_sanitized_metrics(path, &raw) {
            Ok(parsed) => inputs.push((rel, parsed)),
            Err(err) => diagnostics.unanalyzable(
                unanalyzable,
                RuleFinding {
                    rule: RULE_ID.to_owned(),
                    file: rel,
                    line: 1,
                    message: format!("Cannot verify {RULE_ID}: {err:#}"),
                    import: None,
                    target: Some("sanitization-or-parse".to_owned()),
                    causes: Vec::new(),
                    uncovered_lines: Vec::new(),
                },
            ),
        }
    }
    Ok((inputs, diagnostics))
}

fn record_missing_input(
    rel: &str,
    error: &std::io::Error,
    session: Option<&AnalysisSession>,
) -> Result<()> {
    let err = CheckInputFailure::source(
        rel,
        format!(
            "Could not read DynamoDB metrics input: {error}. Verify metricsPaths and permissions."
        ),
    );
    let Some(session) = session else {
        return Err(err.into());
    };
    session.record_check_failure(CheckFailure {
        consumer: RULE_ID.to_owned(),
        file: err.file,
        property: err.property,
        message: err.message,
    });
    Ok(())
}

use std::path::Path;
