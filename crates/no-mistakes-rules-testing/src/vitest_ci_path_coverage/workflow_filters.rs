mod callers;
mod extract;
mod step;
mod triggers;
mod values;
mod workflow_paths;

use super::{
    globs::{selected_by, PredicateQuantifier},
    RuleFinding, RULE_ID,
};
use no_mistakes_rule_kernel::source_access::RuleSources;
use no_mistakes_workflow_topology::ci_workflows::{ParsedWorkflowSet, WorkflowDocumentErrorKind};
use serde::Deserialize;
use std::path::Path;
use triggers::WorkflowTriggers;
pub use triggers::{InvalidTriggerGlob, UnknownCaller};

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
    triggers: WorkflowTriggers,
}

impl CiFilter {
    pub fn workflow_allows(&self, path: &str) -> bool {
        self.triggers.allows(path)
    }

    /// The first uncompilable `paths` or `paths-ignore` glob on this workflow or a caller.
    pub fn invalid_trigger_glob(&self) -> Option<&InvalidTriggerGlob> {
        self.triggers.invalid_glob()
    }

    /// Why it is unknown which file changes start the workflow, when it has no
    /// file events of its own.
    pub fn unknown_caller(&self) -> Option<&UnknownCaller> {
        self.triggers.unknown_caller_only()
    }

    /// The edits that let the workflow start for a path that it leaves out.
    pub fn trigger_fixes(&self) -> std::collections::BTreeSet<String> {
        self.triggers.fixes()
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
    // `selectors` choose the filters to read. A caller counts without one.
    let callers = callers::WorkflowCallers::from_parsed(parsed);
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
            extract::from_value(root, (rel, value), &callers, selectors, sources);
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
