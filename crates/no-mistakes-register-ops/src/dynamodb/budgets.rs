mod discovery;
mod inputs;
use anyhow::Result;
use no_mistakes_core::codebase::analysis_session::AnalysisSession;
use no_mistakes_core::codebase::rules::analysis_policy::AnalysisDiagnostics;
use no_mistakes_core::codebase::rules::path_filter::retain_scoped;
use no_mistakes_core::codebase::rules::{
    check_with_borrowed_source_store, selected_rule_files_matching_with_sources, sort_findings,
    suppress_rule_findings_with_sources,
};
use no_mistakes_core::codebase::ts_source::SourceStore;
use no_mistakes_core::config::v2::{schema::RuleDef, NoMistakesConfig};
use no_mistakes_dynamodb_engine::budgets::model::DynamodbAccessBudgetsOptions;
use no_mistakes_dynamodb_engine::budgets::{evaluate_loaded_metrics, violations_to_findings};
use no_mistakes_rule_kernel::config::rules::entry_message::with_message;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::{Path, PathBuf};

pub const RULE_ID: &str = no_mistakes_core::codebase::rules::dynamodb_access_budgets::RULE_ID;
pub type Options = DynamodbAccessBudgetsOptions;

pub(super) fn check_with_files(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
) -> Result<Vec<RuleFinding>> {
    check_with_borrowed_source_store(root, config, files, |root, config, files, sources| {
        diagnostics_prepared(root, config, files, sources, None, false).map(|d| d.findings)
    })
}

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
        suppress_rule_findings_with_sources(root, &mut diagnostics.findings, sources);
    }
    sort_findings(&mut diagnostics.findings);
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
        inputs::load_metrics_inputs(root, &candidate_paths, sources, session, unanalyzable)?;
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
            .map(|p| no_mistakes_core::config::resolve(root, Path::new(p)))
            .collect();
        (explicit, false)
    } else if !options.include.is_empty() || !options.exclude.is_empty() {
        let mut raw: Vec<_> = files
            .iter()
            .filter(|p| discovery::is_metrics_file(p))
            .cloned()
            .collect();
        if !options.include.is_empty() {
            retain_scoped(root, RULE_ID, &options.include, &[], &mut raw)?;
        }
        let mut positive_config = config.clone();
        for project in positive_config.projects.values_mut() {
            project.exclude.clear();
        }
        let mut positive_rule = rule.clone();
        positive_rule.exclude.clear();
        let positive = selected_rule_files_matching_with_sources(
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
    let mut scoped = selected_rule_files_matching_with_sources(
        root,
        config,
        rule,
        &candidates,
        sources,
        |_| true,
    )?;
    if !options.exclude.is_empty() {
        retain_scoped(root, RULE_ID, &[], &options.exclude, &mut scoped)?;
    }
    Ok((scoped, discovery_empty))
}

#[cfg(test)]
mod tests;
