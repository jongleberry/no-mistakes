use super::github_actions_workflow_files::gha_kind;
use super::{selected_rule_files, sort_findings, suppress_rule_findings_with_sources};
use crate::codebase::ts_source::{relative_slash_path, SourceStore};
use crate::config::v2::{schema::RuleDef, NoMistakesConfig};
use anyhow::Result;
use no_mistakes_rule_kernel::{file_diagnostics::AnalysisDiagnostics, finding::RuleFinding};
pub use no_mistakes_rules_actions::runner_policy::RULE_ID;
use no_mistakes_rules_actions::runner_policy::{
    aggregate::aggregate_rule_application,
    options::{compile, validate_options, CompiledOptions, Options},
    scan::WorkflowScan,
};
use rayon::prelude::*;
use scan::scan_workflow_with_message;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

mod scan;
mod workflow_yaml;

pub(crate) fn compile_exclude_paths(rule: &RuleDef) -> Result<globset::GlobSet> {
    Ok(compile(rule.strict_rule_options()?)?.exclude_paths)
}

pub(in crate::codebase::rules) fn validate_rule(rule: &RuleDef) -> Result<()> {
    let options: Options = rule.strict_rule_options()?;
    validate_options(&options)
}

pub fn check(root: &Path, config: &NoMistakesConfig) -> Result<Vec<RuleFinding>> {
    let root = crate::codebase::ts_resolver::normalize_path(root);
    super::check_sourced_standalone(&root, config, check_with_files)
}

super::diagnostic_source_rule_entrypoints!();

pub fn diagnostics_with_files_and_sources(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    sources: &SourceStore,
    defer_suppression: bool,
) -> Result<AnalysisDiagnostics> {
    Ok(diagnostics_with_coverage(root, config, files, sources, defer_suppression)?.0)
}

pub fn diagnostics_with_coverage(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    sources: &SourceStore,
    defer_suppression: bool,
) -> Result<(AnalysisDiagnostics, bool)> {
    let mut output = AnalysisDiagnostics::default();
    let apps = config.rule_applications(RULE_ID);
    let mut bare_covered = !apps.is_empty();
    for rule in apps {
        let raw: Options = rule.strict_rule_options()?;
        let opts = compile(raw)?;
        let selected = selected_workflow_paths(root, config, rule, files, &opts)?;
        sources.guard_workflows(selected.iter().cloned());
        let excluded_workflows = excluded_workflow_names(root, files, &selected);
        let policy = config.effective_rule_analysis(rule)?.unanalyzable;
        let scans: Vec<WorkflowScan> = selected
            .par_iter()
            .map(|path| {
                let rel = relative_slash_path(root, path);
                scan_workflow_with_message(
                    root,
                    path,
                    &rel,
                    sources,
                    &opts,
                    policy,
                    rule.message.as_deref(),
                )
            })
            .collect();
        let (app, covered) =
            aggregate_rule_application(scans, &opts, &excluded_workflows, rule.message.as_deref());
        if !covered {
            bare_covered = false;
        }
        output.append(app);
    }
    if !defer_suppression {
        suppress_rule_findings_with_sources(root, &mut output.findings, sources);
        suppress_rule_findings_with_sources(root, &mut output.advisories, sources);
    }
    sort_findings(&mut output.findings);
    sort_findings(&mut output.advisories);
    Ok((output, bare_covered))
}

fn excluded_workflow_names(
    root: &Path,
    files: &[PathBuf],
    selected: &BTreeSet<PathBuf>,
) -> BTreeSet<String> {
    files
        .iter()
        .filter_map(|path| {
            let rel = relative_slash_path(root, path);
            (SourceStore::is_workflow_path(root, path)
                && gha_kind(&rel) == Some(false)
                && !selected.contains(path))
            .then(|| {
                rel.strip_prefix(".github/workflows/")
                    .unwrap_or(&rel)
                    .to_owned()
            })
        })
        .collect()
}

pub(crate) fn workflow_selected(
    root: &Path,
    path: &Path,
    exclude_paths: &globset::GlobSet,
) -> bool {
    let rel = relative_slash_path(root, path);
    SourceStore::is_workflow_path(root, path)
        && gha_kind(&rel) == Some(false)
        && !exclude_paths.is_match(rel.as_str())
}

fn selected_workflow_paths(
    root: &Path,
    config: &NoMistakesConfig,
    rule: &RuleDef,
    files: &[PathBuf],
    opts: &CompiledOptions,
) -> Result<BTreeSet<PathBuf>> {
    let paths = selected_rule_files(root, config, rule, files)?;
    Ok(paths
        .into_iter()
        .filter(|path| workflow_selected(root, path, &opts.exclude_paths))
        .collect())
}

pub(super) fn workflows_needing_runner_document(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
) -> Result<BTreeSet<PathBuf>> {
    let mut paths = BTreeSet::new();
    for rule in config.rule_applications(RULE_ID) {
        let opts = compile(rule.strict_rule_options()?)?;
        paths.extend(selected_workflow_paths(root, config, rule, files, &opts)?);
    }
    Ok(paths)
}

pub fn guard_selected_workflows(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    sources: &SourceStore,
) {
    for rule in config.rule_applications(RULE_ID) {
        let Ok(raw) = rule.strict_rule_options() else {
            continue;
        };
        let Ok(opts) = compile(raw) else {
            continue;
        };
        if let Ok(paths) = selected_workflow_paths(root, config, rule, files, &opts) {
            sources.guard_workflows(paths);
        }
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod mixed_array_tests;

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod native_path_tests;

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod matrix_tests;

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod matrix_dynamic_tests;

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod budget_tests;

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod policy_tests;

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod policy_unicode_tests;
