use super::file_diagnostics::sorted;
use super::host::{ActionsRuleHost, FileSelection};
use super::workflow_files::{gha_kind, unreadable_finding};
use crate::cache_key_policy::{evaluate, hit, local_action_dir, options, RULE_ID};
use anyhow::Result;
use no_mistakes_invocation::RepoPath;
use no_mistakes_rule_kernel::config::analysis_policy::Unanalyzable;
use no_mistakes_rule_kernel::config::rules::entry_message::with_message;
use no_mistakes_rule_kernel::config::rules::RuleDef;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::paths::relative_slash_path;
use no_mistakes_rule_kernel::suppression::suppress_rule_findings_with_sources;
use no_mistakes_rule_kernel::validate_options::finish;
use rayon::prelude::*;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

#[cfg(test)]
mod tests;

pub fn collect_config_errors(
    host: &impl ActionsRuleHost,
    config_path: Option<&Path>,
    errors: &mut Vec<String>,
) {
    super::file_diagnostics::collect_config_errors(
        host,
        config_path,
        RULE_ID,
        &|rule| collect_application_errors(host, rule),
        errors,
    );
}

pub fn collect_application_errors(
    host: &impl ActionsRuleHost,
    rule: &RuleDef,
) -> Result<BTreeSet<String>> {
    super::file_diagnostics::collect_filter_and_option_errors(host, rule, options::collect_errors)
}

pub fn diagnostics_with_files_and_sources(
    host: &impl ActionsRuleHost,
    files: &[PathBuf],
    defer_suppression: bool,
) -> Result<AnalysisDiagnostics> {
    let mut errors = Vec::new();
    collect_config_errors(host, None, &mut errors);
    finish(errors)?;
    let mut output = AnalysisDiagnostics::default();
    for rule in host.rule_applications(RULE_ID) {
        output.append(diagnostics_for_application(
            host,
            rule,
            files,
            defer_suppression,
            None,
            None,
        )?);
    }
    if !defer_suppression {
        let root = host.root();
        suppress_rule_findings_with_sources(root, &mut output.findings, host);
        suppress_rule_findings_with_sources(root, &mut output.advisories, host);
    }
    Ok(sorted(output))
}

/// Evaluate one rule application, optionally tracking allowed-pattern usage
/// and reporting every scanned workflow file through `checked` for the audit.
pub fn diagnostics_for_application(
    host: &impl ActionsRuleHost,
    rule: &RuleDef,
    files: &[PathBuf],
    defer_suppression: bool,
    usage: Option<&no_mistakes_rule_kernel::allow_usage::AllowUsage>,
    checked: Option<&(dyn Fn(&Path) + Sync)>,
) -> Result<AnalysisDiagnostics> {
    let application = Application {
        options: rule.try_rule_options()?,
        message: rule
            .message
            .as_deref()
            .map(str::trim)
            .filter(|msg| !msg.is_empty()),
        unanalyzable: host.effective_rule_analysis(rule)?.unanalyzable,
    };
    options::validate(&application.options)?;
    let selected = host
        .select_rule_files(rule, files, FileSelection::default())?
        .files;
    let mut output = AnalysisDiagnostics::default();
    let batches: Vec<_> = selected
        .par_iter()
        .map(|path| check_path(host, path, &application, defer_suppression, usage, checked))
        .collect();
    for batch in batches {
        output.append(batch);
    }
    Ok(output)
}

struct Application<'a> {
    options: options::Options,
    message: Option<&'a str>,
    unanalyzable: Unanalyzable,
}

fn check_path(
    host: &impl ActionsRuleHost,
    path: &Path,
    application: &Application<'_>,
    defer_suppression: bool,
    usage: Option<&no_mistakes_rule_kernel::allow_usage::AllowUsage>,
    checked: Option<&(dyn Fn(&Path) + Sync)>,
) -> AnalysisDiagnostics {
    let root = host.root();
    let rel = relative_slash_path(root, path);
    let Some(action) = gha_kind(&rel) else {
        return AnalysisDiagnostics::default();
    };
    let audit = no_mistakes_rule_kernel::allow_usage::AuditContext::new(
        application.unanalyzable,
        application.message,
        usage,
    );
    match host.read_path(path) {
        Ok(source) => {
            let outcome = evaluate(
                &rel,
                &source,
                action,
                &application.options,
                &|uses| read_local_action(host, root, uses),
                audit,
            );
            if outcome.complete {
                if let Some(checked) = checked {
                    checked(path);
                }
            }
            outcome.diagnostics
        }
        Err(error) => AnalysisDiagnostics {
            findings: unreadable_finding(host, &error, defer_suppression, |line| {
                hit(
                    &rel,
                    line,
                    with_message(
                        application.message,
                        format!(
                            "Cannot read GitHub Actions YAML as UTF-8 ({error}); restore a readable file so cache keys can be checked."
                        ),
                    ),
                )
            })
            .into_iter()
            .collect(),
            ..Default::default()
        },
    }
}

fn read_local_action(host: &impl ActionsRuleHost, root: &Path, uses: &str) -> Option<String> {
    let rel = local_action_dir(uses)?;
    let action_dir = RepoPath::resolve_native_path(root, Path::new(rel));
    for name in ["action.yml", "action.yaml"] {
        let path = action_dir.join(name);
        // Returning None leaves the local action unproven so the cache step fails closed.
        // ast-grep-ignore: no-discarded-source-read
        if let Ok(text) = host.read_path(&path) {
            return Some(text.to_string());
        }
    }
    None
}
