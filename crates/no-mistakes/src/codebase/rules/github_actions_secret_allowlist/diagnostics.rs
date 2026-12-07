use super::{Options, RULE_ID};
use crate::codebase::rules;
use crate::codebase::ts_source::{relative_slash_path, SourceStore};
use crate::config::v2::{NoMistakesConfig, Unanalyzable};
use anyhow::Result;
use no_mistakes_invocation::RepoPath;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rules_actions::cache_key_policy::local_action_dir;
use no_mistakes_rules_actions::download_integrity::gha_kind;
use no_mistakes_rules_actions::secret_allowlist::{
    check_source, compile_options, unresolved, CompiledOptions, LocalAction,
};
use rayon::prelude::*;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

pub(super) fn run(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    sources: &SourceStore,
    defer_suppression: bool,
) -> Result<AnalysisDiagnostics> {
    let mut diagnostics = AnalysisDiagnostics::default();
    for rule in config.rule_applications(RULE_ID) {
        let options: Options = rule.try_rule_options()?;
        let compiled = compile_options(&options)?;
        if compiled.is_empty() {
            continue;
        }
        let selected = rules::selected_rule_files(root, config, rule, files)?;
        let policy = config.effective_rule_analysis(rule)?.unanalyzable;
        let per_file: Vec<_> = selected
            .par_iter()
            .map(|path| check_file(root, path, sources, policy, defer_suppression, &compiled))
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
    if !defer_suppression {
        rules::suppress_rule_findings_with_sources(root, &mut diagnostics.findings, sources);
        rules::suppress_rule_findings_with_sources(root, &mut diagnostics.advisories, sources);
    }
    rules::sort_findings(&mut diagnostics.findings);
    rules::sort_findings(&mut diagnostics.advisories);
    Ok(diagnostics)
}

fn check_file(
    root: &Path,
    path: &Path,
    sources: &SourceStore,
    policy: Unanalyzable,
    defer_suppression: bool,
    options: &CompiledOptions,
) -> AnalysisDiagnostics {
    let rel = relative_slash_path(root, path);
    if gha_kind(&rel) != Some(false) || !options.governs_workflow(&rel) {
        return AnalysisDiagnostics::default();
    }
    match sources.read_path(path) {
        Ok(source) => check_source(&rel, &source, policy, options, &|uses| {
            load_local_action(root, sources, uses)
        }),
        Err(error) => {
            let mut diagnostics = AnalysisDiagnostics::default();
            let finding = rules::github_actions_workflow_files::unreadable_finding(
                &error,
                defer_suppression,
                |line| {
                    unresolved(
                        &rel,
                        line,
                        "unanalyzable",
                        &format!("cannot read workflow source as UTF-8 ({error})"),
                    )
                },
            );
            if let Some(finding) = finding {
                diagnostics.unanalyzable(policy, finding);
            }
            diagnostics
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
