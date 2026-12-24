mod callers;
mod extract;
mod step;
mod values;
mod workflow_paths;

use super::{
    globs::{selected_by, selected_by_paths_filter, PredicateQuantifier},
    RuleFinding, RULE_ID,
};
use no_mistakes_rule_kernel::source_access::RuleSources;
use no_mistakes_workflow_topology::ci_workflows::{ParsedWorkflowSet, WorkflowDocumentErrorKind};
use serde::Deserialize;
use std::path::Path;
use workflow_paths::WorkflowPathFilters;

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
    /// Whether the globs of the filter select the path.
    pub fn selects(&self, path: &str) -> bool {
        selected_by_paths_filter(&self.compiled, self.quantifier, path)
    }

    /// Whether a change to the path starts the workflow of the filter.
    pub fn workflow_allows(&self, path: &str) -> bool {
        self.workflow_paths.allows(path)
    }

    /// Whether the filter is in a reusable workflow that nothing calls.
    pub fn is_not_called(&self) -> bool {
        matches!(self.workflow_paths, WorkflowPathFilters::NotCalled)
    }

    /// The `paths` and `paths-ignore` keys that limit the workflow.
    pub(super) fn trigger_keys(&self) -> impl Iterator<Item = &str> {
        let predicates = match &self.workflow_paths {
            WorkflowPathFilters::Restricted(predicates) => predicates.as_slice(),
            _ => &[],
        };
        predicates.iter().map(|predicate| predicate.key.as_str())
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
    let callers = callers::Callers::new(parsed);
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
            extract::from_value(root, rel, value, selectors, &callers, sources);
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
