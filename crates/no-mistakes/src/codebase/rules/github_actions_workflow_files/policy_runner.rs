use crate::codebase::rules::{self};
use crate::codebase::ts_source::{relative_slash_path, SourceStore};
use crate::config::v2::{NoMistakesConfig, Unanalyzable};
use anyhow::Result;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::finding::RuleFinding;
use rayon::prelude::*;
use serde::de::DeserializeOwned;
use std::path::{Path, PathBuf};

pub(in crate::codebase::rules) struct RuleRunContext<'a> {
    pub(in crate::codebase::rules) root: &'a Path,
    pub(in crate::codebase::rules) config: &'a NoMistakesConfig,
    pub(in crate::codebase::rules) files: &'a [PathBuf],
    pub(in crate::codebase::rules) sources: &'a SourceStore,
    pub(in crate::codebase::rules) rule_id: &'a str,
    pub(in crate::codebase::rules) defer_suppression: bool,
}

pub(in crate::codebase::rules) fn run_parallel_rule<Options, Compiled>(
    ctx: &RuleRunContext<'_>,
    compile: impl Fn(&Options) -> Result<Option<Compiled>>,
    check: impl Fn(&str, &Path, Unanalyzable, &Compiled) -> AnalysisDiagnostics + Sync,
) -> Result<AnalysisDiagnostics>
where
    Options: DeserializeOwned + Default,
    Compiled: Sync,
{
    let mut diagnostics = AnalysisDiagnostics::default();
    for rule in ctx.config.rule_applications(ctx.rule_id) {
        let options: Options = rule.try_rule_options()?;
        let Some(compiled) = compile(&options)? else {
            continue;
        };
        let selected = rules::selected_rule_files(ctx.root, ctx.config, rule, ctx.files)?;
        let policy = ctx.config.effective_rule_analysis(rule)?.unanalyzable;
        let per_file: Vec<_> = selected
            .par_iter()
            .map(|path| {
                let rel = relative_slash_path(ctx.root, path);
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
                    finding.message.clone_from(message);
                }
            }
            diagnostics.append(result);
        }
    }
    if !ctx.defer_suppression {
        rules::suppress_rule_findings_with_sources(ctx.root, &mut diagnostics.findings, ctx.sources);
        rules::suppress_rule_findings_with_sources(
            ctx.root,
            &mut diagnostics.advisories,
            ctx.sources,
        );
    }
    rules::sort_findings(&mut diagnostics.findings);
    rules::sort_findings(&mut diagnostics.advisories);
    Ok(diagnostics)
}

pub(in crate::codebase::rules) fn unreadable_diagnostic(
    rel: &str,
    error: &std::io::Error,
    policy: Unanalyzable,
    defer_suppression: bool,
    finding: impl FnOnce(&str, usize, &str, &str) -> RuleFinding,
) -> AnalysisDiagnostics {
    let mut diagnostics = AnalysisDiagnostics::default();
    let item = super::unreadable_finding(error, defer_suppression, |line| {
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
