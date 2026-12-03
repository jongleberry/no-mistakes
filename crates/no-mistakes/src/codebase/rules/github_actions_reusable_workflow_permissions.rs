use super::github_actions_workflow_files::{gha_kind, job_lines, parse_yaml, read_workflow_source};
use super::{selected_rule_files, sort_findings, suppress_rule_findings_with_sources};
use crate::codebase::ts_source::{relative_slash_path, SourceStore};
use crate::config::v2::{NoMistakesConfig, Unanalyzable};
use anyhow::Result;
use no_mistakes_rule_kernel::{file_diagnostics::AnalysisDiagnostics, finding::RuleFinding};
use rayon::prelude::*;
use serde::Deserialize;
use serde_yaml::Value;
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

mod grants;
mod workflow_source;
use grants::{effective, missing_scopes, requests};
use workflow_source::read_permissions_workflow;
pub const RULE_ID: &str = "github-actions-reusable-workflow-permissions";

#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub(in crate::codebase::rules) struct Options {}

pub(crate) fn check_with_files(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
) -> Result<Vec<RuleFinding>> {
    super::check_with_borrowed_source_store(root, config, files, |root, config, files, sources| {
        check_with_files_and_sources(root, config, files, sources, false)
    })
}

pub(crate) fn check_with_files_and_sources(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    sources: &SourceStore,
    defer_suppression: bool,
) -> Result<Vec<RuleFinding>> {
    diagnostics_with_files_and_sources(root, config, files, sources, defer_suppression)
        .map(|output| output.findings)
}

pub fn diagnostics_with_files_and_sources(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    sources: &SourceStore,
    defer_suppression: bool,
) -> Result<AnalysisDiagnostics> {
    let workflows: BTreeMap<_, _> = files
        .iter()
        .filter_map(|path| {
            let rel = relative_slash_path(root, path);
            (gha_kind(&rel) == Some(false)).then_some((rel, path))
        })
        .collect();

    let runner_paths = super::github_actions_runner_policy::workflows_needing_runner_document(
        root, config, files,
    )?;
    sources.guard_workflows(runner_paths.iter().cloned());
    let mut output = AnalysisDiagnostics::default();
    for rule in config.rule_applications(RULE_ID) {
        let _: Options = rule.try_rule_options()?;
        let selected = selected_rule_files(root, config, rule, files)?;
        let policy = config.effective_rule_analysis(rule)?.unanalyzable;
        let results: Vec<_> = selected
            .par_iter()
            .filter_map(|path| {
                let rel = relative_slash_path(root, path);
                (gha_kind(&rel) == Some(false)).then(|| {
                    scan(
                        root,
                        path,
                        &rel,
                        sources,
                        &workflows,
                        policy,
                        (!runner_paths.is_empty(), runner_paths.contains(path)),
                    )
                })
            })
            .collect();
        for mut result in results {
            if let Some(message) = &rule.message {
                for finding in result.findings.iter_mut().chain(&mut result.advisories) {
                    finding.message.clone_from(message);
                }
            }
            output.append(result);
        }
    }
    if !defer_suppression {
        suppress_rule_findings_with_sources(root, &mut output.findings, sources);
        suppress_rule_findings_with_sources(root, &mut output.advisories, sources);
    }
    sort_findings(&mut output.findings);
    sort_findings(&mut output.advisories);
    Ok(output)
}

fn scan(
    root: &Path,
    path: &Path,
    rel: &str,
    sources: &SourceStore,
    workflows: &BTreeMap<String, &PathBuf>,
    policy: Unanalyzable,
    (enforce_containment, share_runner_document): (bool, bool),
) -> AnalysisDiagnostics {
    let mut result = AnalysisDiagnostics::default();
    let loaded =
        read_permissions_workflow(root, path, sources, enforce_containment).and_then(|source| {
            parse_yaml(root, path, sources, &source, RULE_ID, true).map(|value| (source, value))
        });
    let (source, caller) = match loaded {
        Ok(loaded) => loaded,
        Err(finding) => {
            result.unanalyzable(policy, *finding);
            return result;
        }
    };
    let Some(jobs) = caller.get("jobs").and_then(Value::as_mapping) else {
        return result;
    };
    let locations = if share_runner_document {
        let document = sources.parse_loaded_positional_yaml(path, &source).ok();
        job_lines::collect_from_document(document.as_deref())
    } else {
        job_lines::collect(&source)
    };
    for (name, job) in jobs {
        let Some(name) = name.as_str() else { continue };
        let Some(target) = job
            .get("uses")
            .and_then(Value::as_str)
            .and_then(|uses| uses.strip_prefix("./").or_else(|| uses.strip_prefix("$/")))
        else {
            continue;
        };
        if gha_kind(target) != Some(false) {
            continue;
        }
        let line = locations.line(name);
        match compare(root, target, sources, workflows, &caller, job, enforce_containment) {
            Ok(missing) if !missing.is_empty() => result.findings.push(finding(rel, line, name, format!(
                "job `{name}` calls `{target}` without granting {}. Grant only the required scopes on the calling job or reduce the called workflow's request.",
                missing.join(", ")
            ))),
            Ok(_) => {}
            Err(reason) => result.unanalyzable(policy, finding(rel, line, name, format!(
                "cannot compare permissions for job `{name}` calling `{target}` ({reason}). Use explicit permissions and a readable local workflow."
            ))),
        }
    }
    result
}

fn compare(
    root: &Path,
    target: &str,
    sources: &SourceStore,
    workflows: &BTreeMap<String, &PathBuf>,
    caller: &Value,
    job: &Value,
    enforce_containment: bool,
) -> Result<Vec<String>, &'static str> {
    let path = workflows
        .get(target)
        .ok_or("local workflow was not found")?;
    let source = read_permissions_workflow(root, path, sources, enforce_containment)
        .map_err(|_| "local workflow could not be read")?;
    let callee = parse_yaml(root, path, sources, &source, RULE_ID, true)
        .map_err(|_| "local workflow YAML could not be parsed")?;
    let requested = requests(&callee)?;
    if requested.is_empty() {
        return Ok(Vec::new());
    }
    let available = effective(caller, job)?
        .ok_or("caller permissions depend on repository or event defaults")?;
    Ok(missing_scopes(&available, requested))
}

fn finding(rel: &str, line: usize, job: &str, detail: String) -> RuleFinding {
    RuleFinding {
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
        rule: RULE_ID.into(),
        file: rel.into(),
        line,
        message: format!("{rel}:{line}: {detail}"),
        import: None,
        target: Some(job.into()),
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
