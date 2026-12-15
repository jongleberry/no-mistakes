use super::file_diagnostics::run_rule_applications;
use super::host::{ActionsRuleHost, FileSelection};
use super::workflow_files::{gha_kind, unreadable_finding};
use crate::max_inline_script_lines::{check_parsed, finding, validate_options, Options, RULE_ID};
use anyhow::Result;
use no_mistakes_rule_kernel::finding::{sort_findings, RuleFinding};
use no_mistakes_rule_kernel::paths::relative_slash_path;
use no_mistakes_rule_kernel::suppression::suppress_rule_findings_with_sources;
use rayon::prelude::*;
use std::path::PathBuf;

#[cfg(test)]
mod tests;

pub fn check_with_files_sources_and_deferred_suppression(
    host: &impl ActionsRuleHost,
    files: &[PathBuf],
    defer_suppression: bool,
) -> Result<Vec<RuleFinding>> {
    let root = host.root();
    let mut findings = run_rule_applications(host, RULE_ID, |rule| {
        let opts: Options = rule.try_rule_options()?;
        validate_options(&opts)?;
        let files = host
            .select_rule_files(rule, files, FileSelection::default())?
            .files;
        Ok(files.par_iter().flat_map(|path| {
            let rel = relative_slash_path(root, path);
            let Some(action) = gha_kind(&rel) else {
                return Vec::new();
            };
            match host.read_path(path) {
                Ok(source) => match host.parse_loaded_yaml(path, &source, true) {
                    Ok(value) => check_parsed(&rel, &source, &value, action, opts.max_lines),
                    Err(error) => vec![finding(&rel, error.line, format!(
                        "Invalid YAML ({error}); fix the YAML so inline script length can be checked."
                    ))],
                },
                Err(error) => unreadable_finding(host, &error, defer_suppression, |line| {
                    finding(
                        &rel,
                        line,
                        format!("Cannot read GitHub Actions YAML as UTF-8 ({error}); restore a readable file so inline script length can be checked."),
                    )
                })
                .into_iter()
                .collect(),
            }
        }).collect())
    })?;
    if !defer_suppression {
        suppress_rule_findings_with_sources(root, &mut findings, host);
    }
    sort_findings(&mut findings);
    Ok(findings)
}
