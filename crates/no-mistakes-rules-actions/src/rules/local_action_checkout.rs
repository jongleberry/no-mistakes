use super::file_diagnostics::{application, sorted};
use super::host::{ActionsRuleHost, FileSelection};
use super::workflow_files::{gha_kind, unreadable_finding};
use crate::local_action_checkout::{check_source, unresolved, Options, RULE_ID};
use anyhow::Result;
use no_mistakes_rule_kernel::config::analysis_policy::Unanalyzable;
use no_mistakes_rule_kernel::file_diagnostics::{AnalysisDiagnostics, InputUncertainty};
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
    let mut output = AnalysisDiagnostics::default();
    for rule in host.rule_applications(RULE_ID) {
        let _: Options = rule.try_rule_options()?;
        let selected = host
            .select_rule_files(rule, files, FileSelection::default())?
            .files;
        let findings = selected
            .par_iter()
            .flat_map(|path| check_file(host, path, Unanalyzable::Report, true).findings)
            .collect();
        output.append(application(
            host,
            rule,
            findings,
            defer_suppression,
            InputUncertainty::ReadOrParse,
        )?);
    }
    Ok(sorted(output))
}

fn check_file(
    host: &impl ActionsRuleHost,
    path: &Path,
    policy: Unanalyzable,
    defer_suppression: bool,
) -> AnalysisDiagnostics {
    let rel = relative_slash_path(host.root(), path);
    if gha_kind(&rel) != Some(false) {
        return AnalysisDiagnostics::default();
    }
    match host.read_path(path) {
        Ok(source) => match host.parse_yaml_path(path) {
            Ok(value) => check_source(&rel, &source, &value, policy),
            Err(error) => {
                let mut diagnostics = AnalysisDiagnostics::default();
                diagnostics.unanalyzable(
                    policy,
                    unresolved(&rel, 1, "unanalyzable", &format!("invalid YAML ({error})")),
                );
                diagnostics
            }
        },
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
