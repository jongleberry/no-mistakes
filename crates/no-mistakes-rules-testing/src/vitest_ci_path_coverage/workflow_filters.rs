mod extract;
mod step;
mod values;
mod workflow_paths;

use super::{
    globs::{selected_by, PredicateQuantifier},
    RuleFinding, RULE_ID,
};
use no_mistakes_rule_kernel::source_access::RuleSources;
use no_mistakes_workflow_topology::ci_graph::relative_slash;
use no_mistakes_workflow_topology::ci_workflows::{ParsedWorkflowSet, WorkflowDocumentErrorKind};
use serde::Deserialize;
use std::path::{Path, PathBuf};
use workflow_paths::{workflow_path_filters, WorkflowPathFilters};

#[cfg(test)]
mod tests;

#[derive(Clone, Deserialize, Default)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct WorkflowSelector {
    pub path: String,
    pub job: String,
    pub step_id: String,
}

#[derive(Debug)]
pub struct CiFilter {
    pub workflow: String,
    pub name: String,
    pub compiled: Vec<Vec<super::globs::CompiledGlob>>,
    pub quantifier: PredicateQuantifier,
    workflow_paths: WorkflowPathFilters,
}

impl CiFilter {
    pub fn workflow_allows(&self, path: &str) -> bool {
        self.workflow_paths.allows(path)
    }
}

pub fn ci_filters_from_parsed_with_sources<S: RuleSources>(
    root: &Path,
    selectors: &[WorkflowSelector],
    parsed: &ParsedWorkflowSet,
    sources: &S,
) -> (Vec<CiFilter>, Vec<RuleFinding>) {
    let mut filters = Vec::new();
    let mut findings = Vec::new();
    for document in &parsed.documents {
        let rel = &document.path;
        if !selector_allows(selectors, rel) {
            continue;
        }
        let value = match &document.value {
            Ok(value) => value,
            Err(error) => {
                let action = match error.kind {
                    WorkflowDocumentErrorKind::Read => "read workflow file",
                    WorkflowDocumentErrorKind::Parse => "parse workflow YAML",
                };
                findings.push(workflow_finding(
                    rel,
                    format!("{rel}: could not {action}: {}", error.message),
                    None,
                ));
                continue;
            }
        };
        let (workflow_filters, workflow_findings) =
            extract::from_value(root, rel, value, selectors, sources);
        filters.extend(workflow_filters);
        findings.extend(workflow_findings);
    }
    sort_filters(&mut filters);
    (filters, findings)
}

pub fn ci_filters_from_paths<S: RuleSources>(
    root: &Path,
    selectors: &[WorkflowSelector],
    workflow_files: Vec<PathBuf>,
    sources: &S,
) -> (Vec<CiFilter>, Vec<RuleFinding>) {
    let mut filters = Vec::new();
    let mut findings = Vec::new();
    for path in workflow_files {
        let rel = relative_slash(root, &path);
        if !selector_allows(selectors, &rel) {
            continue;
        }
        let source = match sources.read_path(&path) {
            Ok(source) => source,
            Err(error) => {
                findings.push(workflow_finding(
                    &rel,
                    format!("{rel}: could not read workflow file: {error}"),
                    None,
                ));
                continue;
            }
        };
        let (workflow_filters, workflow_findings) =
            extract::from_workflow(root, &rel, &source, selectors, sources);
        filters.extend(workflow_filters);
        findings.extend(workflow_findings);
    }
    sort_filters(&mut filters);
    (filters, findings)
}

fn selector_allows(selectors: &[WorkflowSelector], rel: &str) -> bool {
    if selectors.is_empty() {
        return true;
    }
    for selector in selectors {
        if selector.path.is_empty() || selector.path == rel {
            return true;
        }
    }
    false
}

fn sort_filters(filters: &mut [CiFilter]) {
    filters.sort_by(|a, b| (&a.workflow, &a.name).cmp(&(&b.workflow, &b.name)));
}

pub(super) fn workflow_finding(file: &str, message: String, target: Option<String>) -> RuleFinding {
    RuleFinding {
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
        rule: RULE_ID.to_string(),
        file: file.to_string(),
        line: 1,
        message,
        import: None,
        target,
    }
}
