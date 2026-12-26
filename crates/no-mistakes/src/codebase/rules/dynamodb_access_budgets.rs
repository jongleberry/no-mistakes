mod discovery;
use no_mistakes_rule_kernel::config::rules::entry_message::with_message;
use super::analysis_policy::AnalysisDiagnostics;
use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::check_outcome::{CheckFailure, CheckInputFailure};
use crate::codebase::ts_source::{relative_slash_path, SourceStore};
use crate::config::v2::{schema::RuleDef, NoMistakesConfig};
use anyhow::Result;
use no_mistakes_dynamodb_engine::budgets::model::{
    DynamoMetricsInput, DynamodbAccessBudgetsOptions,
};
use no_mistakes_dynamodb_engine::budgets::sanitize::parse_sanitized_metrics;
use no_mistakes_dynamodb_engine::budgets::{evaluate_loaded_metrics, violations_to_findings};
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::{Path, PathBuf};

pub const RULE_ID: &str = "dynamodb-access-budgets";
pub type Options = DynamodbAccessBudgetsOptions;

pub(super) fn check_with_files(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
) -> Result<Vec<RuleFinding>> {
    super::check_with_borrowed_source_store(root, config, files, |root, config, files, sources| {
        diagnostics_prepared(root, config, files, sources, None, false).map(|d| d.findings)
    })
}

#[doc(hidden)]
pub fn diagnostics_prepared(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    sources: &SourceStore,
    session: Option<&AnalysisSession>,
    defer_suppression: bool,
) -> Result<AnalysisDiagnostics> {
    let mut diagnostics = AnalysisDiagnostics::default();
    for rule in config.rule_applications(RULE_ID) {
        let mut app_diag = evaluate_application(root, config, rule, files, sources, session)?;
        if let Some(prefix) = rule.message.as_deref() {
            for f in app_diag.findings.iter_mut().chain(&mut app_diag.advisories) {
                if f.rule == RULE_ID {
                    f.message = with_message(Some(prefix), std::mem::take(&mut f.message));
                }
            }
        }
        diagnostics.append(app_diag);
    }
    if !defer_suppression {
        super::suppress_rule_findings_with_sources(root, &mut diagnostics.findings, sources);
    }
    super::sort_findings(&mut diagnostics.findings);
    Ok(diagnostics)
}

fn evaluate_application(
    root: &Path,
    config: &NoMistakesConfig,
    rule: &RuleDef,
    files: &[PathBuf],
    sources: &SourceStore,
    session: Option<&AnalysisSession>,
) -> Result<AnalysisDiagnostics> {
    let options: Options = rule.try_rule_options()?;
    options.validate()?;
    let unanalyzable = config.effective_rule_analysis(rule)?.unanalyzable;
    let (candidate_paths, discovery_empty) =
        resolve_candidate_paths(root, config, rule, &options, files, sources)?;
    let (inputs, mut diagnostics) =
        load_metrics_inputs(root, &candidate_paths, sources, session, unanalyzable)?;
    let mut report = evaluate_loaded_metrics(&inputs, &options, candidate_paths.len())?;
    if discovery_empty && options.metrics.is_none() && report.scenarios.is_empty() {
        discovery::report_empty(&options, &mut report.violations);
    }
    for mut finding in violations_to_findings(RULE_ID, &report) {
        discovery::locate_in_config((root, config, sources, rule), &mut finding);
        if discovery::is_unanalyzable(finding.target.as_deref()) {
            diagnostics.unanalyzable(unanalyzable, finding);
        } else {
            diagnostics.findings.push(finding);
        }
    }
    Ok(diagnostics)
}

fn resolve_candidate_paths(
    root: &Path,
    config: &NoMistakesConfig,
    rule: &RuleDef,
    options: &Options,
    files: &[PathBuf],
    sources: &SourceStore,
) -> Result<(Vec<PathBuf>, bool)> {
    let (candidates, discovery_empty) = if !options.metrics_paths.is_empty() {
        let explicit: Vec<PathBuf> = options
            .metrics_paths
            .iter()
            .map(|p| crate::config::resolve(root, Path::new(p)))
            .collect();
        (explicit, false)
    } else if !options.include.is_empty() || !options.exclude.is_empty() {
        let mut raw: Vec<_> = files
            .iter()
            .filter(|p| discovery::is_metrics_file(p))
            .cloned()
            .collect();
        if !options.include.is_empty() {
            super::path_filter::retain_scoped(root, RULE_ID, &options.include, &[], &mut raw)?;
        }
        let mut positive_config = config.clone();
        for project in positive_config.projects.values_mut() {
            project.exclude.clear();
        }
        let mut positive_rule = rule.clone();
        positive_rule.exclude.clear();
        let positive = super::selected_rule_files_matching_with_sources(
            root,
            &positive_config,
            &positive_rule,
            &raw,
            sources,
            |_| true,
        )?;
        let empty = positive.is_empty();
        (positive, empty)
    } else {
        let configured = options.default_budget.is_some() || !options.budgets.is_empty();
        return Ok((Vec::new(), configured));
    };
    let mut scoped = super::selected_rule_files_matching_with_sources(
        root,
        config,
        rule,
        &candidates,
        sources,
        |_| true,
    )?;
    if !options.exclude.is_empty() {
        super::path_filter::retain_scoped(root, RULE_ID, &[], &options.exclude, &mut scoped)?;
    }
    Ok((scoped, discovery_empty))
}

fn load_metrics_inputs(
    root: &Path,
    candidate_paths: &[PathBuf],
    sources: &SourceStore,
    session: Option<&AnalysisSession>,
    unanalyzable: crate::config::v2::Unanalyzable,
) -> Result<(Vec<(String, DynamoMetricsInput)>, AnalysisDiagnostics)> {
    let mut inputs = Vec::new();
    let mut diagnostics = AnalysisDiagnostics::default();
    for path in candidate_paths {
        let rel = relative_slash_path(root, path);
        let raw = match sources.read_source_path(path) {
            Ok(raw) => raw,
            Err(error) => { record_missing_input(&rel, &error, session)?; continue; }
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

fn record_missing_input(rel: &str, error: &std::io::Error, session: Option<&AnalysisSession>) -> Result<()> {
    let err = CheckInputFailure::source(
        rel,
        format!("Could not read DynamoDB metrics input: {error}. Verify metricsPaths and permissions."),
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

#[cfg(test)]
#[path = "dynamodb_access_budgets_tests.rs"]
mod dynamodb_access_budgets_tests;
