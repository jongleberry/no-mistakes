use super::file_diagnostics::finish_diagnostics;
use super::file_matching::matching_files;
use super::host::{ActionsRuleHost, FileSelection, SelectedRuleFiles};
use super::workflow_files::{gha_kind, unreadable_finding};
use crate::workflow_script_paths::{
    emit::finding,
    options::{self, CompiledOptions, Options},
    RULE_ID,
};
use anyhow::Result;
use no_mistakes_rule_kernel::config::analysis_policy::Unanalyzable;
use no_mistakes_rule_kernel::config::rules::RuleDef;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rule_kernel::paths::relative_slash_path;
use rayon::prelude::*;
use std::path::{Path, PathBuf};

mod composites;
#[cfg(test)]
mod tests;
mod workflow;

pub fn check_with_files_sources_and_deferred_suppression(
    host: &impl ActionsRuleHost,
    files: &[PathBuf],
    defer_suppression: bool,
) -> Result<Vec<RuleFinding>> {
    diagnostics_with_files_and_sources(host, files, defer_suppression).map(|output| output.findings)
}

pub(super) struct RunCtx<'a, H> {
    pub(super) host: &'a H,
    pub(super) compiled: &'a CompiledOptions,
    pub(super) unanalyzable: Unanalyzable,
    pub(super) rule_message: Option<&'a str>,
    pub(super) defer_suppression: bool,
}

pub fn diagnostics_with_files_and_sources(
    host: &impl ActionsRuleHost,
    files: &[PathBuf],
    defer_suppression: bool,
) -> Result<AnalysisDiagnostics> {
    let root = host.root();
    let mut output = AnalysisDiagnostics::default();
    for rule in host.rule_applications(RULE_ID) {
        let raw: Options = rule.try_rule_options()?;
        let compiled = options::compile(raw)?;
        let SelectedRuleFiles {
            files: selected,
            roots,
        } = host.select_rule_files(rule, files, FileSelection::default())?;
        let selected = if compiled.include.is_empty() {
            selected
        } else {
            matching_files(root, &compiled.include, &selected, &roots)?
        };
        let unanalyzable = resolve_unanalyzable(host, rule)?;
        if compiled.script_dirs.is_empty() {
            continue;
        }
        let ctx = RunCtx {
            host,
            compiled: &compiled,
            unanalyzable,
            rule_message: rule.message.as_deref(),
            defer_suppression,
        };
        let chunks: Vec<_> = selected
            .par_iter()
            .filter_map(|path| {
                let rel = relative_slash_path(root, path);
                (gha_kind(&rel) == Some(false)).then(|| check_path(&ctx, path, &rel))
            })
            .collect();
        for chunk in chunks {
            output.append(chunk);
        }
    }
    Ok(finish_diagnostics(host, output, defer_suppression))
}

fn check_path<H: ActionsRuleHost>(
    ctx: &RunCtx<'_, H>,
    path: &Path,
    rel: &str,
) -> AnalysisDiagnostics {
    match ctx.host.read_path(path) {
        Ok(source) => workflow::check_source(ctx, path, rel, &source),
        Err(error) => {
            let mut diag = AnalysisDiagnostics::default();
            let item = unreadable_finding(ctx.host, &error, ctx.defer_suppression, |line| {
                finding(
                    rel,
                    line,
                    no_mistakes_rule_kernel::config::rules::entry_message::with_message(
                        ctx.rule_message,
                        format!(
                            "{rel}:{line}: cannot read workflow as UTF-8 ({error}); fix the file encoding so workflow path filters can be checked."
                        ),
                    ),
                    "unanalyzable",
                )
            });
            if let Some(item) = item {
                diag.unanalyzable(ctx.unanalyzable, item);
            }
            diag
        }
    }
}

fn resolve_unanalyzable(host: &impl ActionsRuleHost, rule: &RuleDef) -> Result<Unanalyzable> {
    if rule.options.get("unanalyzable").is_some() || host.unanalyzable_override().is_some() {
        Ok(host.effective_rule_analysis(rule)?.unanalyzable)
    } else {
        Ok(Unanalyzable::Advise)
    }
}
