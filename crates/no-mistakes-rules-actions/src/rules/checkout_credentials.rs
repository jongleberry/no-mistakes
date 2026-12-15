use super::file_diagnostics::{finish_diagnostics, sorted};
use super::host::{ActionsRuleHost, FileSelection};
use super::workflow_files::{gha_kind, unreadable_finding};
use crate::checkout_credentials::{analyze_with_default_branch, RULE_ID};
use anyhow::Result;
use no_mistakes_rule_kernel::config::analysis_policy::Unanalyzable;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rule_kernel::paths::relative_slash_path;
use rayon::prelude::*;
use serde::Deserialize;
use std::path::{Path, PathBuf};

#[cfg(test)]
mod tests;

/// `assumeWriteWhenUnspecified` defaults to false. Unknown option keys are rejected.
#[derive(Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct Options {
    pub assume_write_when_unspecified: bool,
    pub default_branch: Option<String>,
}

impl Options {
    pub fn default_branch<'a>(&'a self, host: &impl ActionsRuleHost) -> Result<Option<&'a str>> {
        self.default_branch_with(&|name| host.is_valid_branch_name(name))
    }

    pub fn default_branch_with<'a>(
        &'a self,
        is_valid: &dyn Fn(&str) -> bool,
    ) -> Result<Option<&'a str>> {
        let Some(branch) = self.default_branch.as_deref() else {
            return Ok(None);
        };
        let branch = branch
            .trim()
            .strip_prefix("refs/heads/")
            .unwrap_or(branch.trim());
        anyhow::ensure!(
            !branch.is_empty()
                && !branch.contains("${{")
                && branch != "refs/pull"
                && !branch.starts_with("refs/pull/")
                && branch != "HEAD"
                && !branch.starts_with('-')
                && is_valid(&format!("refs/heads/{branch}")),
            "{RULE_ID}: options.defaultBranch must be a nonempty literal base branch name accepted by Git"
        );
        Ok(Some(branch))
    }
}

pub fn validate_options(options: &Options, is_valid: &dyn Fn(&str) -> bool) -> Result<()> {
    options.default_branch_with(is_valid).map(drop)
}

pub fn diagnostics_with_files_and_sources(
    host: &impl ActionsRuleHost,
    files: &[PathBuf],
    defer_suppression: bool,
) -> Result<AnalysisDiagnostics> {
    let mut diagnostics = AnalysisDiagnostics::default();
    for rule in host.rule_applications(RULE_ID) {
        let options: Options = rule.try_rule_options()?;
        let default_branch = options.default_branch(host)?;
        let selected = host
            .select_rule_files(rule, files, FileSelection::default())?
            .files;
        let policy = host.effective_rule_analysis(rule)?.unanalyzable;
        let per_file: Vec<_> = selected
            .par_iter()
            .map(|path| {
                check_file(
                    host,
                    path,
                    options.assume_write_when_unspecified,
                    policy,
                    defer_suppression,
                    default_branch,
                )
            })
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
    assume_unspecified: bool,
    policy: Unanalyzable,
    defer_suppression: bool,
    default_branch: Option<&str>,
) -> AnalysisDiagnostics {
    let mut diagnostics = AnalysisDiagnostics::default();
    let rel = relative_slash_path(host.root(), path);
    if gha_kind(&rel) != Some(false) {
        return diagnostics;
    }
    match host.read_path(path) {
        Ok(content) => {
            diagnostics = analyze_with_default_branch(
                &rel,
                &content,
                assume_unspecified,
                policy,
                default_branch,
            );
        }
        Err(error) => {
            let finding = unreadable_finding(host, &error, defer_suppression, |line| {
                let message = format!(
                    "{rel}:{line}: job `unknown` step unknown: cannot read GitHub Actions \
                     source as UTF-8 ({error}); checkout credentials could not be checked. \
                     Restore readable UTF-8 YAML and set with.persist-credentials to literal \
                     false so later steps cannot reuse write credentials."
                );
                RuleFinding {
                    causes: Vec::new(),
                    uncovered_lines: Vec::new(),
                    rule: RULE_ID.to_string(),
                    file: rel.clone(),
                    line,
                    message,
                    import: None,
                    target: Some("unanalyzable".to_string()),
                }
            });
            if let Some(finding) = finding {
                diagnostics.unanalyzable(policy, finding);
            }
        }
    }
    diagnostics
}
