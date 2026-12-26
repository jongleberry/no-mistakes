//! Rust `gh-api-argument-safety` check rule for shell scripts and GitHub Actions workflows.

use anyhow::Result;
use no_mistakes_core::codebase::rules::host as rules;
use no_mistakes_core::codebase::rules::rule_set::ActionsRule;
use no_mistakes_core::codebase::ts_source::{relative_slash_path, SourceStore};
use no_mistakes_core::config::v2::{schema::RuleDef, NoMistakesConfig, Unanalyzable};
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::finding::sort_findings;
use no_mistakes_rule_kernel::validate_options::{nonblank, option};
use no_mistakes_rules_actions::download_integrity::gha_kind;
use no_mistakes_rules_actions::gh_api_shell::{
    check_shell_source, check_workflow_yaml, has_shebang, ShellMessageConfig,
};
use rayon::prelude::*;
use serde::Deserialize;
use std::path::{Path, PathBuf};

pub use no_mistakes_rules_actions::gh_api_shell::RULE_ID;

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct Options {
    pub method_message: Option<String>,
    pub shell_quoting_message: Option<String>,
}

pub(crate) fn validate_rule(
    rule: &RuleDef,
    _context: &no_mistakes_rule_kernel::validate_options::ValidationContext<'_, NoMistakesConfig>,
) -> Result<()> {
    let options: Options = rule.strict_rule_options()?;
    validate_options(&options)
}

pub(crate) fn validate_options(options: &Options) -> Result<()> {
    if let Some(message) = options.method_message.as_deref() {
        nonblank(RULE_ID, option("methodMessage"), message)?;
    }
    if let Some(message) = options.shell_quoting_message.as_deref() {
        nonblank(RULE_ID, option("shellQuotingMessage"), message)?;
    }
    Ok(())
}

pub(super) const RULE: ActionsRule = ActionsRule {
    validate: |rule, context| validate_rule(rule, context),
    diagnostics: |host, files, defer| {
        diagnostics_with_files_and_sources(host.root, host.config, files, host.sources, defer)
    },
};

pub fn diagnostics_with_files_and_sources(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    sources: &SourceStore,
    defer_suppression: bool,
) -> Result<AnalysisDiagnostics> {
    let mut output = AnalysisDiagnostics::default();
    for app in config.rule_applications(RULE_ID) {
        let policy = config.effective_rule_analysis(app)?.unanalyzable;
        let options: Options = app.try_rule_options()?;
        validate_options(&options)?;
        let selected = rules::selected_rule_files(root, config, app, files)?;
        let ctx = ScanCtx {
            root,
            sources,
            policy,
            messages: ShellMessageConfig {
                method_message: options.method_message.as_deref(),
                shell_quoting_message: options.shell_quoting_message.as_deref(),
                rule_message: app.message.as_deref(),
            },
            has_include: !app.include.is_empty(),
        };
        let chunks: Vec<_> = selected
            .par_iter()
            .filter_map(|path| scan_path(&ctx, path))
            .collect();
        for chunk in chunks {
            output.append(chunk);
        }
    }
    if !defer_suppression {
        rules::suppress_rule_findings_with_sources(root, &mut output.findings, sources);
        rules::suppress_rule_findings_with_sources(root, &mut output.advisories, sources);
    }
    sort_findings(&mut output.findings);
    output.findings.dedup();
    sort_findings(&mut output.advisories);
    output.advisories.dedup();
    Ok(output)
}

struct ScanCtx<'a> {
    root: &'a Path,
    sources: &'a SourceStore,
    policy: Unanalyzable,
    messages: ShellMessageConfig<'a>,
    has_include: bool,
}

fn scan_path(ctx: &ScanCtx<'_>, path: &Path) -> Option<AnalysisDiagnostics> {
    let rel = relative_slash_path(ctx.root, path);
    if let Some(action) = gha_kind(&rel).or_else(|| is_custom_action_manifest(&rel).then_some(true))
    {
        return Some(read_and_check(ctx, path, |source| {
            check_workflow_yaml(&rel, source, action, ctx.policy, ctx.messages)
        }));
    }
    if is_shell_extension(path) {
        return Some(read_and_check(ctx, path, |source| {
            check_shell_source(&rel, source, ctx.policy, ctx.messages)
        }));
    }
    if ctx.has_include {
        let source = rules::checked_source(ctx.sources, path, ctx.root, RULE_ID).ok()?;
        return has_shebang(&source)
            .then(|| check_shell_source(&rel, &source, ctx.policy, ctx.messages));
    }
    None
}

fn read_and_check(
    ctx: &ScanCtx<'_>,
    path: &Path,
    run: impl FnOnce(&str) -> AnalysisDiagnostics,
) -> AnalysisDiagnostics {
    match rules::checked_source(ctx.sources, path, ctx.root, RULE_ID) {
        Ok(source) => run(&source),
        Err(mut err) => {
            err.message = no_mistakes_rule_kernel::config::rules::entry_message::with_message(
                ctx.messages.rule_message,
                err.message,
            );
            let mut diag = AnalysisDiagnostics::default();
            diag.unanalyzable(ctx.policy, *err);
            diag
        }
    }
}

pub(crate) fn is_shell_extension(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| matches!(e, "sh" | "bash" | "zsh" | "dash" | "ash" | "ksh"))
}

pub(crate) fn is_custom_action_manifest(rel: &str) -> bool {
    rel == "action.yml"
        || rel == "action.yaml"
        || rel.ends_with("/action.yml")
        || rel.ends_with("/action.yaml")
}
