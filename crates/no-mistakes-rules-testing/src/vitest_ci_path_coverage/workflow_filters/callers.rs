use super::triggers::{UnknownCaller, WorkflowTriggers};
use super::workflow_paths::{workflow_path_filters, workflow_starts, WorkflowPathFilters};
use no_mistakes_workflow_topology::ci_workflows::ParsedWorkflowSet;
use no_mistakes_workflow_topology::workflow_topology::workflow_values::call_edge;
use serde_yaml::Value;
use std::collections::{BTreeMap, BTreeSet};

/// Which workflows call each reusable workflow of the repository.
pub(super) struct WorkflowCallers<'a> {
    by_target: BTreeMap<String, BTreeMap<&'a str, &'a Value>>,
}

impl<'a> WorkflowCallers<'a> {
    pub(super) fn from_parsed(parsed: &'a ParsedWorkflowSet) -> Self {
        let mut by_target = BTreeMap::<String, BTreeMap<&str, &Value>>::new();
        for document in &parsed.documents {
            let Ok(value) = &document.value else { continue };
            for target in local_call_targets(value) {
                by_target
                    .entry(target)
                    .or_default()
                    .insert(&document.path, value);
            }
        }
        Self { by_target }
    }

    /// Joins the file events of a workflow with those of every workflow that
    /// reaches it through `workflow_call`.
    pub(super) fn triggers(&self, workflow: &'a str, value: &'a Value) -> WorkflowTriggers {
        let mut seen = BTreeSet::from([workflow]);
        let mut pending = vec![(workflow, value)];
        let mut triggers = WorkflowTriggers::default();
        let mut uncalled = BTreeSet::new();
        while let Some((path, value)) = pending.pop() {
            match workflow_path_filters(value) {
                WorkflowPathFilters::Unrestricted => {
                    return WorkflowTriggers {
                        unrestricted: true,
                        ..Default::default()
                    }
                }
                WorkflowPathFilters::Restricted(predicates) => triggers.limits.extend(
                    predicates
                        .into_iter()
                        .map(|predicate| (path.to_string(), predicate)),
                ),
                WorkflowPathFilters::NotFileTriggered => {}
            }
            let start = workflow_starts(value);
            if start.by_event {
                triggers.starts.insert(path.to_string());
            }
            if !start.by_call {
                continue;
            }
            let Some(callers) = self.by_target.get(path) else {
                uncalled.insert(path.to_string());
                continue;
            };
            pending.extend(
                callers
                    .iter()
                    .map(|(caller, value)| (*caller, *value))
                    .filter(|(caller, _)| seen.insert(*caller)),
            );
        }
        triggers.unknown = match uncalled.into_iter().next() {
            Some(workflow) => Some(UnknownCaller::Uncalled(workflow)),
            None => triggers.starts.is_empty().then_some(UnknownCaller::Cycle),
        };
        triggers
    }
}

fn local_call_targets(workflow: &Value) -> impl Iterator<Item = String> + '_ {
    workflow
        .get("jobs")
        .and_then(Value::as_mapping)
        .into_iter()
        .flatten()
        .filter_map(|(job_id, job)| {
            let uses = job.get("uses")?.as_str()?.trim();
            // GitHub reads `$/` as the repository of the calling workflow, so
            // it names the same file as `./`.
            let target = match uses.strip_prefix("$/") {
                Some(path) => format!("./{path}"),
                None => uses.to_string(),
            };
            call_edge(job_id.as_str().unwrap_or_default(), &target, job).to
        })
}
