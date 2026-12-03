use super::github_actions_workflow_files::gha_kind;
use super::{selected_rule_files, sort_findings, suppress_rule_findings_with_sources};
use crate::codebase::ts_source::{relative_slash_path, SourceStore};
use crate::config::v2::NoMistakesConfig;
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

pub(in crate::codebase::rules) use options::validate_rule;
use options::{Options, RequiredJobKey, WorkflowJob};
use scan::{scan_workflow, WorkflowScan};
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
        let selected = selected_rule_files(root, config, rule, files)?;
        let selected_workflows: BTreeSet<String> = selected
            .iter()
            .filter_map(|path| {
                let rel = relative_slash_path(root, path);
                (gha_kind(&rel) == Some(false)).then_some(rel)
            })
            .collect();
        let excluded_workflows: BTreeSet<String> = files
            .iter()
            .filter_map(|path| {
                let rel = relative_slash_path(root, path);
                (gha_kind(&rel) == Some(false)
                    && (!selected_workflows.contains(&rel)
                        || opts.exclude_paths.is_match(rel.as_str())))
                .then(|| rel.strip_prefix(".github/workflows/").unwrap_or(&rel).to_owned())
            })
            .collect();
        let policy = config.effective_rule_analysis(rule)?.unanalyzable;
        let scans: Vec<WorkflowScan> = selected
            .par_iter()
            .filter_map(|path| {
                let rel = relative_slash_path(root, path);
                (gha_kind(&rel) == Some(false) && !opts.exclude_paths.is_match(rel.as_str()))
                    .then(|| scan_workflow(root, path, &rel, sources, &opts, policy))
            })
            .collect();
        let mut app = AnalysisDiagnostics::default();
        let mut jobs_lines: BTreeMap<String, usize> = BTreeMap::new();
        let mut job_lines: BTreeMap<WorkflowJob, usize> = BTreeMap::new();
        let mut actual_by_label: BTreeMap<String, BTreeMap<WorkflowJob, usize>> = BTreeMap::new();
        let mut matched_required: BTreeSet<RequiredJobKey> = BTreeSet::new();
        let mut unresolved_workflows: BTreeSet<String> = BTreeSet::new();
        let mut unresolved_jobs: BTreeSet<WorkflowJob> = BTreeSet::new();
        for scan in scans {
            if scan.unresolved_workflow {
                unresolved_workflows.insert(scan.workflow.clone());
            }
            unresolved_jobs.extend(scan.unresolved_jobs);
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
                    .entry(label.to_ascii_lowercase())
                    .or_default()
                    .insert(wj, line);
            }
            matched_required.extend(scan.matched_required);
            app.append(scan.diagnostics);
        }
        let unresolved = UnresolvedContext {
            workflows: &unresolved_workflows,
            excluded_workflows: &excluded_workflows,
            jobs: &unresolved_jobs,
        };
        check_missing_required(&opts, &matched_required, &jobs_lines, &unresolved, &mut app);
        check_exact_label_jobs(
            &opts,
            &actual_by_label,
            &job_lines,
            &jobs_lines,
            &unresolved,
            &mut app,
        );
        if let Some(message) = &rule.message {
            for item in app.findings.iter_mut().chain(&mut app.advisories) {
                item.message.clone_from(message);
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

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod boundary_tests;
