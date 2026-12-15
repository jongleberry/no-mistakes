use super::host::ActionsRuleHost;
use super::workflow_files::gha_kind;
use super::workflow_files::policy_runner::{
    run_parallel_rule, unreadable_diagnostic, RuleRunContext,
};
use crate::secret_allowlist::{
    check_source, compile_options, unresolved, CompiledOptions, LocalAction, Options, RULE_ID,
};
use anyhow::Result;
use no_mistakes_invocation::RepoPath;
use no_mistakes_rule_kernel::config::analysis_policy::Unanalyzable;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use std::path::{Path, PathBuf};

#[cfg(test)]
mod tests;

pub fn diagnostics_with_files_and_sources(
    host: &impl ActionsRuleHost,
    files: &[PathBuf],
    defer_suppression: bool,
) -> Result<AnalysisDiagnostics> {
    let ctx = RuleRunContext {
        host,
        files,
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
            check_file(host, rel, path, policy, defer_suppression, compiled)
        },
    )
}

fn check_file(
    host: &impl ActionsRuleHost,
    rel: &str,
    path: &Path,
    policy: Unanalyzable,
    defer_suppression: bool,
    options: &CompiledOptions,
) -> AnalysisDiagnostics {
    if gha_kind(rel) != Some(false) || !options.governs_workflow(rel) {
        return AnalysisDiagnostics::default();
    }
    match host.read_path(path) {
        Ok(source) => check_source(rel, &source, policy, options, &|uses| {
            load_local_action(host, uses)
        }),
        Err(error) => {
            unreadable_diagnostic(host, rel, &error, policy, defer_suppression, unresolved)
        }
    }
}

fn load_local_action(host: &impl ActionsRuleHost, uses: &str) -> LocalAction {
    let root = host.root();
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
        return LocalAction::Unresolved {
            error: format!("invalid local action path `{trimmed}`"),
        };
    };
    for name in ["action.yml", "action.yaml", "Dockerfile"] {
        if let Ok(action_repo) = dir_repo
            .as_ref()
            .map_or_else(|| RepoPath::parse(name), |repo| repo.join(name))
        {
            let candidate = action_repo.to_os_path(root);
            let rel = action_repo.into_string();
            let Some(validated) = host.validated_regular_path(&candidate) else {
                continue;
            };
            if name == "Dockerfile" {
                return LocalAction::Missing;
            }
            match host.read_path(&validated) {
                Ok(source) => {
                    return LocalAction::Found {
                        rel,
                        source: source.to_string(),
                    };
                }
                Err(error) => {
                    return LocalAction::Unreadable {
                        rel,
                        error: error.to_string(),
                    };
                }
            }
        }
    }
    LocalAction::Unresolved {
        error: format!("missing local action manifest for `{trimmed}`"),
    }
}
