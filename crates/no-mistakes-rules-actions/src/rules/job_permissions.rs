use super::file_diagnostics::{finish_diagnostics, sorted};
use super::host::{ActionsRuleHost, FileSelection};
use super::workflow_files::{gha_kind, unreadable_finding};
use crate::job_permissions::{check_source, unresolved, validate_options, Options, RULE_ID};
use anyhow::Result;
use no_mistakes_rule_kernel::config::analysis_policy::Unanalyzable;
use no_mistakes_rule_kernel::config::rules::entry_message::with_message;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::paths::relative_slash_path;
use rayon::prelude::*;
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
        validate_options(&options)?;
        let selected = host
            .select_rule_files(rule, files, FileSelection::default())?
            .files;
        let policy = host.effective_rule_analysis(rule)?.unanalyzable;
        let per_file: Vec<_> = selected
            .par_iter()
            .map(|path| check_file(host, path, policy, defer_suppression, &options))
            .collect();
        for mut result in per_file {
            if let Some(message) = &rule.message {
                for finding in result
                    .findings
                    .iter_mut()
                    .chain(result.advisories.iter_mut())
                {
                    finding.message =
                        with_message(Some(message), std::mem::take(&mut finding.message));
                }
            }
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
    policy: Unanalyzable,
    defer_suppression: bool,
    options: &Options,
) -> AnalysisDiagnostics {
    let rel = relative_slash_path(host.root(), path);
    if gha_kind(&rel) != Some(false) {
        return AnalysisDiagnostics::default();
    }
    match host.read_path(path) {
        Ok(source) => check_source(&rel, &source, policy, options),
        Err(error) => {
            let mut diagnostics = AnalysisDiagnostics::default();
            let finding = unreadable_finding(host, &error, defer_suppression, |line| {
                unresolved(
                    &rel,
                    line,
                    "unanalyzable",
                    &format!("cannot read workflow source as UTF-8 ({error})"),
                )
            });
            if let Some(finding) = finding {
                diagnostics.unanalyzable(policy, finding);
            }
            diagnostics
        }
    }
}
