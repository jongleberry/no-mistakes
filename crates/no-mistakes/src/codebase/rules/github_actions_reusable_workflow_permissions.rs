use super::github_actions_workflow_files::{gha_kind, job_lines, parse_yaml, read_workflow_source};
use super::{selected_rule_files, sort_findings, suppress_rule_findings_with_sources};
use crate::codebase::rules::source_access;
use crate::codebase::ts_source::{relative_slash_path, SourceStore};
use crate::codebase::yaml_document::SingleDocumentError;
use crate::config::v2::{NoMistakesConfig, Unanalyzable};
use anyhow::Result;
use no_mistakes_rule_kernel::{file_diagnostics::AnalysisDiagnostics, finding::RuleFinding};
pub(in crate::codebase::rules) use no_mistakes_rules_actions::reusable_workflow_permissions::Options;
use no_mistakes_rules_actions::reusable_workflow_permissions::{
    first_duplicate_mapping_key_line, scan_caller_workflow, CalleeError, LoadedWorkflow,
};
use rayon::prelude::*;
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

mod workflow_source;
use workflow_source::{read_permissions_workflow, WorkflowReadError};
pub const RULE_ID: &str = no_mistakes_rules_actions::reusable_workflow_permissions::RULE_ID;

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
    sources.guard_workflows(runner_paths);
    let mut output = AnalysisDiagnostics::default();
    for rule in config.rule_applications(RULE_ID) {
        let _: Options = rule.try_rule_options()?;
        let selected = selected_rule_files(root, config, rule, files)?;
        let policy = config.effective_rule_analysis(rule)?.unanalyzable;
        let results: Vec<_> = selected
            .par_iter()
            .filter_map(|path| {
                let rel = relative_slash_path(root, path);
                (gha_kind(&rel) == Some(false))
                    .then(|| scan(root, path, &rel, sources, &workflows, policy))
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
) -> AnalysisDiagnostics {
    let mut result = AnalysisDiagnostics::default();
    let source = match read_permissions_workflow(root, path, sources) {
        Ok(source) => source,
        Err(error) => {
            result.unanalyzable(policy, *error.into_finding());
            return result;
        }
    };
    let caller = match parse_permissions_workflow(
        root,
        path,
        sources,
        &source,
        sources.workflow_is_guarded(path),
    ) {
        Ok(caller) => caller,
        Err(finding) => {
            result.unanalyzable(policy, *finding);
            return result;
        }
    };
    scan_caller_workflow(
        rel,
        &caller,
        policy,
        || job_lines::collect(&source),
        |target| load_callee(root, target, sources, workflows),
    )
}

fn parse_permissions_workflow(
    root: &Path,
    path: &Path,
    sources: &SourceStore,
    source: &str,
    share_runner_document: bool,
) -> Result<LoadedWorkflow, Box<RuleFinding>> {
    if !share_runner_document {
        return parse_yaml(root, path, sources, source, RULE_ID, true).map(LoadedWorkflow::Value);
    }
    match sources.parse_loaded_positional_yaml(path, source) {
        Ok(document) => {
            if let Some(line) = first_duplicate_mapping_key_line(&document) {
                return Err(yaml_parse_finding(root, path, line));
            }
            Ok(LoadedWorkflow::Document(document))
        }
        Err(SingleDocumentError::Empty) => Ok(LoadedWorkflow::Empty),
        Err(error) => Err(yaml_parse_finding(root, path, error.syntax_line())),
    }
}

fn yaml_parse_finding(root: &Path, path: &Path, line: usize) -> Box<RuleFinding> {
    let mut finding = source_access::unanalyzable_source(
        root,
        path,
        RULE_ID,
        format_args!("YAML could not be parsed as a single workflow document"),
    );
    finding.line = line;
    Box::new(finding)
}

fn load_callee(
    root: &Path,
    target: &str,
    sources: &SourceStore,
    workflows: &BTreeMap<String, &PathBuf>,
) -> Result<LoadedWorkflow, CalleeError> {
    let path = workflows
        .get(target)
        .ok_or(CalleeError::Reason("local workflow was not found"))?;
    let source = read_permissions_workflow(root, path, sources).map_err(|error| match error {
        WorkflowReadError::OutsideCheckout(_) => CalleeError::OutsideCheckout,
        WorkflowReadError::ReadFailure(_) => CalleeError::Reason("local workflow could not be read"),
    })?;
    parse_permissions_workflow(
        root,
        path,
        sources,
        &source,
        sources.workflow_is_guarded(path),
    )
    .map_err(|_| CalleeError::Reason("local workflow YAML could not be parsed"))
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
