use super::workflow_paths::{is_reusable, workflow_path_filters, WorkflowPathFilters};
use no_mistakes_workflow_topology::ci_workflows::ParsedWorkflowSet;
use no_mistakes_workflow_topology::workflow_topology::workflow_values::call_edge;
use serde_yaml::Value;
use std::collections::{BTreeMap, BTreeSet};

/// The local workflows that call each reusable workflow. It covers every parsed
/// workflow, because `options.workflows` selects filters and not callers.
pub(super) struct Callers<'a> {
    by_target: BTreeMap<String, Vec<(&'a str, &'a Value)>>,
}

impl<'a> Callers<'a> {
    pub(super) fn new(parsed: &'a ParsedWorkflowSet) -> Self {
        let mut by_target = BTreeMap::<_, Vec<_>>::new();
        for document in &parsed.documents {
            let Ok(value) = &document.value else {
                continue;
            };
            for target in local_call_targets(value) {
                by_target
                    .entry(target)
                    .or_default()
                    .push((document.path.as_str(), value));
            }
        }
        Self { by_target }
    }

    /// The file triggers that can start the workflow at `rel`: its own, and
    /// for a reusable workflow those of its callers at any depth.
    pub(super) fn workflow_paths(&self, rel: &str, value: &Value) -> WorkflowPathFilters {
        let mut paths = workflow_path_filters(rel, value);
        let mut visited = BTreeSet::from([rel]);
        let mut pending = vec![(rel, value)];
        while let Some((rel, value)) = pending.pop() {
            if !is_reusable(value) {
                continue;
            }
            for &(caller, value) in self.by_target.get(rel).into_iter().flatten() {
                if visited.insert(caller) {
                    paths = paths.join(workflow_path_filters(caller, value));
                    pending.push((caller, value));
                }
            }
        }
        paths
    }
}

fn local_call_targets(workflow: &Value) -> impl Iterator<Item = String> + '_ {
    let jobs = workflow.get("jobs").and_then(Value::as_mapping);
    jobs.into_iter().flatten().filter_map(|(id, job)| {
        let uses = job.get("uses")?.as_str()?;
        // `$/` names the repository of the workflow file, as `./` does.
        let target = match uses.strip_prefix("$/") {
            Some(path) => format!("./{path}"),
            None => uses.to_string(),
        };
        call_edge(id.as_str().unwrap_or_default(), &target, job).to
    })
}
