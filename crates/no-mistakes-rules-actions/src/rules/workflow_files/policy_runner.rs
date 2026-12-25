use super::super::file_diagnostics::finish_diagnostics;
use super::super::host::{ActionsRuleHost, FileSelection};
use super::unreadable_finding;
use anyhow::Result;
use no_mistakes_rule_kernel::config::analysis_policy::Unanalyzable;
use no_mistakes_rule_kernel::config::rules::entry_message::with_message;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rule_kernel::paths::relative_slash_path;
use rayon::prelude::*;
use serde::de::DeserializeOwned;
use std::path::{Path, PathBuf};

pub struct RuleRunContext<'a, H: ActionsRuleHost> {
    pub host: &'a H,
    pub files: &'a [PathBuf],
    pub rule_id: &'a str,
    pub defer_suppression: bool,
}

pub fn run_parallel_rule<H, Options, Compiled>(
    ctx: &RuleRunContext<'_, H>,
    compile: impl Fn(&Options) -> Result<Option<Compiled>>,
    check: impl Fn(&str, &Path, Unanalyzable, &Compiled) -> AnalysisDiagnostics + Sync,
) -> Result<AnalysisDiagnostics>
where
    H: ActionsRuleHost,
    Options: DeserializeOwned + Default,
    Compiled: Sync,
{
    let mut diagnostics = AnalysisDiagnostics::default();
    let root = ctx.host.root();
    for rule in ctx.host.rule_applications(ctx.rule_id) {
        let options: Options = rule.try_rule_options()?;
        let Some(compiled) = compile(&options)? else {
            continue;
        };
        let selected = ctx
            .host
            .select_rule_files(rule, ctx.files, FileSelection::default())?
            .files;
        let policy = ctx.host.effective_rule_analysis(rule)?.unanalyzable;
        let per_file: Vec<_> = selected
            .par_iter()
            .map(|path| {
                let rel = relative_slash_path(root, path);
                check(&rel, path, policy, &compiled)
            })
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
    Ok(finish_diagnostics(
        ctx.host,
        diagnostics,
        ctx.defer_suppression,
    ))
}

pub fn unreadable_diagnostic(
    host: &impl ActionsRuleHost,
    rel: &str,
    error: &std::io::Error,
    policy: Unanalyzable,
    defer_suppression: bool,
    finding: impl FnOnce(&str, usize, &str, &str) -> RuleFinding,
) -> AnalysisDiagnostics {
    let mut diagnostics = AnalysisDiagnostics::default();
    let item = unreadable_finding(host, error, defer_suppression, |line| {
        finding(
            rel,
            line,
            "unanalyzable",
            &format!("cannot read workflow source as UTF-8 ({error})"),
        )
    });
    if let Some(item) = item {
        diagnostics.unanalyzable(policy, item);
    }
    diagnostics
}
