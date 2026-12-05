use super::github_actions_workflow_files::gha_kind;
use super::{selected_rule_files, sort_findings, suppress_rule_findings_with_sources};
use crate::codebase::ts_source::{relative_slash_path, SourceStore};
use crate::config::v2::{schema::RuleDef, NoMistakesConfig};
use anyhow::Result;
use no_mistakes_rule_kernel::{file_diagnostics::AnalysisDiagnostics, finding::RuleFinding};
use rayon::prelude::*;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

mod locations;
mod matrix;
mod matrix_expand;
mod options;
mod policy;
mod scan;
mod summary;
mod suppression_accounting;
mod workflow_yaml;

pub(in crate::codebase::rules) use options::validate_rule;
use options::{label_identity, Options, RequiredJobKey, WorkflowJob};
use scan::{scan_workflow_with_message, WorkflowScan};
use summary::{check_exact_label_jobs, check_missing_required, UnresolvedContext};

pub const RULE_ID: &str = "github-actions-runner-policy";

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
    let mut output = AnalysisDiagnostics::default();
    for rule in config.rule_applications(RULE_ID) {
        let raw: Options = rule.strict_rule_options()?;
        let opts = options::compile(raw)?;
        let selected = selected_workflow_paths(root, config, rule, files, &opts)?;
        sources.guard_workflows(selected.iter().cloned());
        let excluded_workflows: BTreeSet<String> = files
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
            .collect();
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
        let mut app = AnalysisDiagnostics::default();
        let mut jobs_lines: BTreeMap<String, usize> = BTreeMap::new();
        let mut job_lines: BTreeMap<WorkflowJob, usize> = BTreeMap::new();
        let mut actual_by_label: BTreeMap<String, BTreeMap<WorkflowJob, usize>> = BTreeMap::new();
        let mut matched_required: BTreeSet<RequiredJobKey> = BTreeSet::new();
        let mut unresolved_workflows: BTreeSet<String> = BTreeSet::new();
        let mut unresolved_jobs: BTreeSet<WorkflowJob> = BTreeSet::new();
        let mut fixed_unresolved_labels = BTreeMap::new();
        for scan in scans {
            if scan.unresolved_workflow {
                unresolved_workflows.insert(scan.workflow.clone());
            }
            unresolved_jobs.extend(scan.unresolved_jobs);
            fixed_unresolved_labels.extend(scan.fixed_unresolved_labels);
            jobs_lines.insert(scan.workflow.clone(), scan.jobs_line);
            for (job, line) in scan.job_lines {
                job_lines.insert(
                    WorkflowJob {
                        workflow: scan.workflow.clone(),
                        job,
                    },
                    line,
                );
            }
            for (label, wj, line) in scan.label_jobs {
                actual_by_label
                    .entry(label_identity(&label))
                    .or_default()
                    .insert(wj, line);
            }
            matched_required.extend(scan.matched_required);
            app.append(scan.diagnostics);
        }
        let unresolved =
            UnresolvedContext::new(&unresolved_workflows, &excluded_workflows, &unresolved_jobs);
        check_missing_required(&opts, &matched_required, &jobs_lines, &unresolved, &mut app);
        check_exact_label_jobs(
            &opts,
            &actual_by_label,
            &fixed_unresolved_labels,
            &job_lines,
            &jobs_lines,
            &unresolved,
            &mut app,
        );
        if let Some(message) = &rule.message {
            for item in app.findings.iter_mut().chain(&mut app.advisories) {
                if item.line != 0 {
                    item.message.clone_from(message);
                }
            }
            for item in &mut app.suppressed {
                if item.line != Some(0) && item.reason != suppression_accounting::COMPACT_REASON {
                    item.reason.clone_from(message);
                }
            }
        }
        output.append(app);
    }
    if !defer_suppression {
        suppress_rule_findings_with_sources(root, &mut output.findings, sources);
        suppress_rule_findings_with_sources(root, &mut output.advisories, sources);
    }
    sort_findings(&mut output.findings);
    sort_findings(&mut output.advisories);
    Ok(output)
}

pub(crate) fn compile_exclude_paths(rule: &RuleDef) -> Result<globset::GlobSet> {
    Ok(options::compile(rule.strict_rule_options()?)?.exclude_paths)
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
    opts: &options::CompiledOptions,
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
        let opts = options::compile(rule.strict_rule_options()?)?;
        paths.extend(selected_workflow_paths(root, config, rule, files, &opts)?);
    }
    Ok(paths)
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod mixed_array_tests;

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[cfg(unix)]
mod native_path_tests;
