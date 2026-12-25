use super::file_diagnostics::finish_diagnostics;
use super::host::{ActionsRuleHost, FileSelection};
use super::runner_policy::workflows_needing_runner_document;
use super::workflow_files::{gha_kind, parse_yaml, read_workflow_source};
use crate::job_lines;
use crate::reusable_workflow_permissions::{
    first_duplicate_mapping_key_line, scan_caller_workflow, CalleeError, LoadedWorkflow, Options,
    RULE_ID,
};
use anyhow::Result;
use no_mistakes_rule_kernel::config::analysis_policy::Unanalyzable;
use no_mistakes_rule_kernel::config::rules::entry_message::with_message;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rule_kernel::paths::relative_slash_path;
use no_mistakes_rule_kernel::source_access::unanalyzable_source;
use rayon::prelude::*;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use workflow_source::{read_permissions_workflow, WorkflowReadError};

#[cfg(test)]
mod tests;
mod workflow_source;

pub fn diagnostics_with_files_and_sources(
    host: &impl ActionsRuleHost,
    files: &[PathBuf],
    defer_suppression: bool,
) -> Result<AnalysisDiagnostics> {
    let root = host.root();
    let workflows: BTreeMap<_, _> = files
        .iter()
        .filter_map(|path| {
            let rel = relative_slash_path(root, path);
            (gha_kind(&rel) == Some(false)).then_some((rel, path))
        })
        .collect();

    let runner_paths = workflows_needing_runner_document(host, files)?;
    host.guard_workflows(runner_paths.into_iter().collect());
    let mut output = AnalysisDiagnostics::default();
    for rule in host.rule_applications(RULE_ID) {
        let _: Options = rule.try_rule_options()?;
        let selected = host
            .select_rule_files(rule, files, FileSelection::default())?
            .files;
        let policy = host.effective_rule_analysis(rule)?.unanalyzable;
        let results: Vec<_> = selected
            .par_iter()
            .filter_map(|path| {
                let rel = relative_slash_path(root, path);
                (gha_kind(&rel) == Some(false)).then(|| scan(host, path, &rel, &workflows, policy))
            })
            .collect();
        for mut result in results {
            if let Some(message) = &rule.message {
                for finding in result.findings.iter_mut().chain(&mut result.advisories) {
                    finding.message =
                        with_message(Some(message), std::mem::take(&mut finding.message));
                }
            }
            output.append(result);
        }
    }
    Ok(finish_diagnostics(host, output, defer_suppression))
}

fn scan(
    host: &impl ActionsRuleHost,
    path: &Path,
    rel: &str,
    workflows: &BTreeMap<String, &PathBuf>,
    policy: Unanalyzable,
) -> AnalysisDiagnostics {
    let mut result = AnalysisDiagnostics::default();
    let source = match read_permissions_workflow(host, path) {
        Ok(source) => source,
        Err(error) => {
            result.unanalyzable(policy, *error.into_finding());
            return result;
        }
    };
    let caller =
        match parse_permissions_workflow(host, path, &source, host.workflow_is_guarded(path)) {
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
        |target| load_callee(host, target, workflows),
    )
}

fn parse_permissions_workflow(
    host: &impl ActionsRuleHost,
    path: &Path,
    source: &str,
    share_runner_document: bool,
) -> Result<LoadedWorkflow, Box<RuleFinding>> {
    if !share_runner_document {
        return parse_yaml(host, path, source, RULE_ID, true).map(LoadedWorkflow::Value);
    }
    match host.parse_loaded_positional_yaml(path, source) {
        Ok(document) => {
            if let Some(line) = first_duplicate_mapping_key_line(&document) {
                return Err(yaml_parse_finding(host.root(), path, line));
            }
            Ok(LoadedWorkflow::Document(document))
        }
        Err(crate::yaml_document::SingleDocumentError::Empty) => Ok(LoadedWorkflow::Empty),
        Err(error) => Err(yaml_parse_finding(host.root(), path, error.syntax_line())),
    }
}

fn yaml_parse_finding(root: &Path, path: &Path, line: usize) -> Box<RuleFinding> {
    let mut finding = unanalyzable_source(
        root,
        path,
        RULE_ID,
        format_args!("YAML could not be parsed as a single workflow document"),
    );
    finding.line = line;
    Box::new(finding)
}

fn load_callee(
    host: &impl ActionsRuleHost,
    target: &str,
    workflows: &BTreeMap<String, &PathBuf>,
) -> Result<LoadedWorkflow, CalleeError> {
    let path = workflows
        .get(target)
        .ok_or(CalleeError::Reason("local workflow was not found"))?;
    let source = read_permissions_workflow(host, path).map_err(|error| match error {
        WorkflowReadError::OutsideCheckout(_) => CalleeError::OutsideCheckout,
        WorkflowReadError::ReadFailure(_) => {
            CalleeError::Reason("local workflow could not be read")
        }
    })?;
    parse_permissions_workflow(host, path, &source, host.workflow_is_guarded(path))
        .map_err(|_| CalleeError::Reason("local workflow YAML could not be parsed"))
}
