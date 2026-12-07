use super::{Options, RULE_ID};
use crate::codebase::rules::github_actions_workflow_files::policy_runner::{
    run_parallel_rule, unreadable_diagnostic, RuleRunContext,
};
use crate::codebase::ts_source::SourceStore;
use crate::config::v2::{NoMistakesConfig, Unanalyzable};
use anyhow::Result;
use no_mistakes_invocation::RepoPath;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rules_actions::cache_key_policy::local_action_dir;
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
    let Some(dir) = local_action_dir(uses) else {
        return LocalAction::Missing;
    };
    let Ok(dir_repo) = RepoPath::parse(dir) else {
        return LocalAction::Missing;
    };
    for name in ["action.yml", "action.yaml"] {
        let Ok(action_repo) = dir_repo.join(name) else {
            continue;
        };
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
    LocalAction::Missing
}
