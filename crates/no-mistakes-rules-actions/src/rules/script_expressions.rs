use super::file_diagnostics::{finish_diagnostics, sorted};
use super::host::{ActionsRuleHost, FileSelection};
use super::workflow_files::unreadable_finding;
use crate::script_expressions::{check_source, compile_patterns, gha_kind, Options, RULE_ID};
use anyhow::Result;
use no_mistakes_rule_kernel::config::analysis_policy::Unanalyzable;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rule_kernel::paths::relative_slash_path;
use rayon::prelude::*;
use regex::Regex;
use std::path::{Path, PathBuf};

#[cfg(test)]
mod tests;

pub fn diagnostics_with_files_and_sources(
    host: &impl ActionsRuleHost,
    files: &[PathBuf],
    defer_suppression: bool,
) -> Result<AnalysisDiagnostics> {
    let mut diagnostics = AnalysisDiagnostics::default();
    for rule in host.rule_applications(RULE_ID) {
        let options: Options = rule.try_rule_options()?;
        let patterns = compile_patterns(&options)?;
        let selected = host
            .select_rule_files(rule, files, FileSelection::default())?
            .files;
        let policy = host.effective_rule_analysis(rule)?.unanalyzable;
        let per_file: Vec<_> = selected
            .par_iter()
            .map(|path| check_file(host, path, &patterns, policy, defer_suppression))
            .collect();
        for result in per_file {
            diagnostics.append(result);
        }
    }
    Ok(sorted(finish_diagnostics(
        host,
        diagnostics,
        defer_suppression,
    )))
}

fn check_file(
    host: &impl ActionsRuleHost,
    path: &Path,
    patterns: &[Regex],
    policy: Unanalyzable,
    defer_suppression: bool,
) -> AnalysisDiagnostics {
    let mut diagnostics = AnalysisDiagnostics::default();
    let rel = relative_slash_path(host.root(), path);
    if gha_kind(&rel).is_none() {
        return diagnostics;
    }
    match host.read_path(path) {
        Ok(content) => diagnostics.findings = check_source(&rel, &content, patterns),
        Err(error) => {
            let finding = unreadable_finding(host, &error, defer_suppression, |line| {
                RuleFinding {
                    causes: Vec::new(),
                    rule: RULE_ID.to_string(),
                    file: rel.clone(),
                    line,
                    message: format!(
                        "{rel}: cannot read GitHub Actions source as UTF-8 ({error}); script expressions could not be checked. Restore a readable UTF-8 file so interpolated input cannot bypass script-injection checks."
                    ),
                    import: None,
                    target: Some("unanalyzable".to_string()),
                    uncovered_lines: Vec::new(),
                }
            });
            if let Some(finding) = finding {
                diagnostics.unanalyzable(policy, finding);
            }
        }
    }
    diagnostics
}
