use super::super::{self as rules};
use super::{collect_config_errors, evaluate, hit, local_action_dir, options, RULE_ID};
use crate::codebase::ts_source::{relative_slash_path, SourceStore};
use crate::config::v2::{NoMistakesConfig, Unanalyzable};
use anyhow::Result;
use no_mistakes_invocation::RepoPath;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use rayon::prelude::*;
use std::path::{Path, PathBuf};

pub fn diagnostics_with_files_and_sources(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    sources: &SourceStore,
    defer_suppression: bool,
) -> Result<AnalysisDiagnostics> {
    let mut errors = Vec::new();
    collect_config_errors(root, None, config, &mut errors);
    rules::validate_options::finish(errors)?;
    let mut output = AnalysisDiagnostics::default();
    for rule in config.rule_applications(RULE_ID) {
        let application = Application {
            options: rule.try_rule_options()?,
            message: rule
                .message
                .as_deref()
                .map(str::trim)
                .filter(|msg| !msg.is_empty()),
            unanalyzable: config.effective_rule_analysis(rule)?.unanalyzable,
        };
        options::validate(&application.options)?;
        let selected = rules::selected_rule_files(root, config, rule, files)?;
        let batches: Vec<_> = selected
            .par_iter()
            .map(|path| check_path(root, path, sources, &application, defer_suppression))
            .collect();
        for batch in batches {
            output.append(batch);
        }
    }
    if !defer_suppression {
        rules::suppress_rule_findings_with_sources(root, &mut output.findings, sources);
        rules::suppress_rule_findings_with_sources(root, &mut output.advisories, sources);
    }
    Ok(rules::file_diagnostics::sorted(output))
}

struct Application<'a> {
    options: options::Options,
    message: Option<&'a str>,
    unanalyzable: Unanalyzable,
}

fn check_path(
    root: &Path,
    path: &Path,
    sources: &SourceStore,
    application: &Application<'_>,
    defer_suppression: bool,
) -> AnalysisDiagnostics {
    let rel = relative_slash_path(root, path);
    let Some(action) = rules::github_actions_workflow_files::gha_kind(&rel) else {
        return AnalysisDiagnostics::default();
    };
    match sources.read_path(path) {
        Ok(source) => evaluate(
            &rel,
            &source,
            action,
            &application.options,
            application.message,
            application.unanalyzable,
            &|uses| read_local_action(root, sources, uses),
        ),
        Err(error) => AnalysisDiagnostics {
            findings: rules::github_actions_workflow_files::unreadable_finding(
                &error,
                defer_suppression,
                |line| {
                    hit(
                        &rel,
                        line,
                        format!(
                            "Cannot read GitHub Actions YAML as UTF-8 ({error}); restore a readable file so cache keys can be checked."
                        ),
                    )
                },
            )
            .into_iter()
            .collect(),
            ..Default::default()
        },
    }
}

fn read_local_action(root: &Path, sources: &SourceStore, uses: &str) -> Option<String> {
    let rel = local_action_dir(uses)?;
    let action_dir = RepoPath::resolve_native_path(root, Path::new(rel));
    for name in ["action.yml", "action.yaml"] {
        let path = action_dir.join(name);
        if let Ok(text) = sources.read_path(&path) {
            return Some(text.to_string());
        }
    }
    None
}

#[cfg(test)]
mod tests;
