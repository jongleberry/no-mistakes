use super::{Options, RULE_ID};
use crate::codebase::rules::github_actions_workflow_files::policy_runner::{
    run_parallel_rule, unreadable_diagnostic, RuleRunContext,
};
use crate::codebase::ts_source::SourceStore;
use crate::config::v2::{NoMistakesConfig, Unanalyzable};
use anyhow::Result;
use no_mistakes_invocation::RepoPath;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rules_actions::download_integrity::gha_kind;
use no_mistakes_rules_actions::secret_allowlist::{
    check_source, compile_options, unresolved, CompiledOptions, LocalAction,
};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

pub(super) fn run(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    sources: &SourceStore,
    defer_suppression: bool,
) -> Result<AnalysisDiagnostics> {
    let ctx = RuleRunContext {
        root,
        config,
        files,
        sources,
        rule_id: RULE_ID,
        defer_suppression,
    };
    run_parallel_rule(
        &ctx,
        |options: &Options| {
            let compiled = compile_options(options)?;
            Ok((!compiled.is_empty()).then_some(compiled))
        },
        |rel, path, policy, compiled| {
            check_file(root, rel, path, sources, policy, defer_suppression, compiled)
        },
    )
}

fn check_file(
    root: &Path,
    rel: &str,
    path: &Path,
    sources: &SourceStore,
    policy: Unanalyzable,
    defer_suppression: bool,
    options: &CompiledOptions,
) -> AnalysisDiagnostics {
    if gha_kind(rel) != Some(false) || !options.governs_workflow(rel) {
        return AnalysisDiagnostics::default();
    }
    match sources.read_path(path) {
        Ok(source) => check_source(rel, &source, policy, options, &|uses| {
            load_local_action(root, sources, uses)
        }),
        Err(error) => {
            unreadable_diagnostic(rel, &error, policy, defer_suppression, unresolved)
        }
    }
}

fn load_local_action(root: &Path, sources: &SourceStore, uses: &str) -> LocalAction {
    let trimmed = uses.trim().trim_matches(['"', '\'']);
    let Some(stripped) = trimmed.strip_prefix("./") else {
        return LocalAction::Missing;
    };
    let dir = stripped.trim_matches('/');
    let dir_repo = if dir.is_empty() {
        None
    } else if let Ok(repo) = RepoPath::parse(dir) {
        Some(repo)
    } else {
        return LocalAction::Unreadable {
            rel: trimmed.to_owned(),
            error: "invalid local action path".to_owned(),
        };
    };
    for name in ["action.yml", "action.yaml"] {
        if let Ok(action_repo) = dir_repo
            .as_ref()
            .map_or_else(|| RepoPath::parse(name), |repo| repo.join(name))
        {
            let candidate = action_repo.to_os_path(root);
            let rel = action_repo.into_string();
            match sources.read_path(&candidate) {
                Ok(source) => {
                    return LocalAction::Found {
                        rel,
                        source: source.to_string(),
                    };
                }
                Err(error) if error.kind() == ErrorKind::NotFound => continue,
                Err(error) => {
                    return LocalAction::Unreadable {
                        rel,
                        error: error.to_string(),
                    };
                }
            }
        }
    }
    let missing_rel = dir_repo
        .and_then(|repo| repo.join("action.yml").ok())
        .map_or_else(|| "action.yml".to_owned(), RepoPath::into_string);
    LocalAction::Unreadable {
        rel: missing_rel,
        error: "missing local action manifest (`action.yml` or `action.yaml`)".to_owned(),
    }
}
