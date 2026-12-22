//! Shell and GitHub Actions workflow scanning adapter for `gh-api-argument-safety`.

use super::options::CompiledOptions;
use super::RULE_ID;
use crate::codebase::rules::docker_build_secrets::diagnostics::load_repo_script;
use crate::codebase::rules::{self, source_access};
use crate::codebase::ts_source::{relative_slash_path, SourceStore};
use no_mistakes_rule_kernel::file_diagnostics::{AnalysisDiagnostics, Unanalyzable};
use no_mistakes_rules_actions::docker_build_secrets::ActionScriptRef as DockerScriptRef;
use no_mistakes_rules_actions::download_integrity::gha_kind;
use no_mistakes_rules_actions::gh_api_shell::{
    check_shell_source, check_workflow_yaml, ActionScriptRef, ShellMessageConfig,
};
use rayon::prelude::*;
use std::path::{Path, PathBuf};

struct ShellScanCtx<'a> {
    root: &'a Path,
    sources: &'a SourceStore,
    options: &'a CompiledOptions,
    messages: ShellMessageConfig<'a>,
    app_exclude: &'a rules::path_filter::GlobMatcher,
    policy: Unanalyzable,
}

pub(super) fn scan_shell_and_workflows(
    root: &Path,
    sources: &SourceStore,
    selected: &[PathBuf],
    options: &CompiledOptions,
    rule_message: Option<&str>,
    app_exclude: &rules::path_filter::GlobMatcher,
    policy: Unanalyzable,
) -> AnalysisDiagnostics {
    let ctx = ShellScanCtx {
        root,
        sources,
        options,
        messages: ShellMessageConfig {
            shell_quoting_message: options.shell_quoting_message.as_deref(),
            rule_message,
        },
        app_exclude,
        policy,
    };
    let chunks: Vec<AnalysisDiagnostics> = selected
        .par_iter()
        .filter_map(|path| scan_path(&ctx, path))
        .collect();
    let mut out = AnalysisDiagnostics::default();
    for chunk in chunks {
        out.append(chunk);
    }
    out
}

fn scan_path(ctx: &ShellScanCtx<'_>, path: &Path) -> Option<AnalysisDiagnostics> {
    let rel = relative_slash_path(ctx.root, path);
    if let Some(action) = gha_kind(&rel) {
        return Some(
            match source_access::checked_source(ctx.sources, path, ctx.root, RULE_ID) {
                Ok(source) => check_yaml(ctx, &rel, &source, action),
                Err(err) => err_diag(ctx.policy, *err),
            },
        );
    }
    if is_custom_action_manifest(&rel) {
        let source = source_access::checked_source(ctx.sources, path, ctx.root, RULE_ID).ok()?;
        return has_action_runs_using(&source).then(|| check_yaml(ctx, &rel, &source, true));
    }
    let is_shell = match &ctx.options.shell_files {
        Some(globs) => globs.is_match(rel.as_str()),
        None => is_shell_extension(path),
    };
    if is_shell {
        return Some(
            match source_access::checked_source(ctx.sources, path, ctx.root, RULE_ID) {
                Ok(source) => check_shell_source(&rel, &source, ctx.policy, ctx.messages),
                Err(err) => err_diag(ctx.policy, *err),
            },
        );
    }
    None
}

fn check_yaml(ctx: &ShellScanCtx<'_>, rel: &str, source: &str, action: bool) -> AnalysisDiagnostics {
    check_workflow_yaml(rel, source, action, ctx.policy, ctx.messages, &|script_rel| {
        if !ctx.app_exclude.is_empty() && ctx.app_exclude.is_match(script_rel) {
            return ActionScriptRef::Missing;
        }
        match load_repo_script(ctx.root, ctx.sources, script_rel) {
            DockerScriptRef::Found(src) => ActionScriptRef::Found(src),
            DockerScriptRef::Unreadable(err) => ActionScriptRef::Unreadable(err),
            DockerScriptRef::Missing => ActionScriptRef::Missing,
        }
    })
}

fn err_diag(policy: Unanalyzable, finding: no_mistakes_rule_kernel::finding::RuleFinding) -> AnalysisDiagnostics {
    let mut diag = AnalysisDiagnostics::default();
    diag.unanalyzable(policy, finding);
    diag
}

fn is_shell_extension(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| matches!(e, "sh" | "bash" | "zsh" | "dash" | "ash" | "ksh"))
}

fn is_custom_action_manifest(rel: &str) -> bool {
    rel == "action.yml"
        || rel == "action.yaml"
        || rel.ends_with("/action.yml")
        || rel.ends_with("/action.yaml")
}

fn has_action_runs_using(source: &str) -> bool {
    serde_yaml::from_str::<serde_yaml::Value>(source)
        .ok()
        .and_then(|v| v.as_mapping()?.get("runs")?.as_mapping()?.get("using")?.as_str().map(|_| true))
        .is_some()
}
