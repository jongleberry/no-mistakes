use super::concurrency_compile::CompiledIntent;
use super::job_inventory::{inventory, job_presence};
use super::merge_availability::MergeAvailability;
use super::LocatedFinding;
use super::Options;
use no_mistakes_workflow_topology::workflow_topology::model::WorkflowTopology;
use std::collections::{BTreeMap, BTreeSet};

pub(super) struct Index<'a> {
    pub(super) jobs: BTreeMap<
        &'a str,
        &'a no_mistakes_workflow_topology::workflow_topology::model::WorkflowJobNode,
    >,
    pub(super) workflows: BTreeMap<
        &'a str,
        &'a no_mistakes_workflow_topology::workflow_topology::model::WorkflowNode,
    >,
    downstream: BTreeMap<&'a str, BTreeSet<&'a str>>,
    upstream: BTreeMap<&'a str, BTreeSet<&'a str>>,
    caller_jobs: BTreeMap<&'a str, BTreeSet<&'a str>>,
}

impl<'a> Index<'a> {
    pub(super) fn new(topology: &'a WorkflowTopology) -> Self {
        let jobs: BTreeMap<&str, _> = topology
            .jobs
            .iter()
            .map(|job| (job.id.as_str(), job))
            .collect();
        let workflows: BTreeMap<&str, _> = topology
            .workflows
            .iter()
            .map(|workflow| (workflow.path.as_str(), workflow))
            .collect();
        let mut downstream: BTreeMap<&str, BTreeSet<&str>> = jobs
            .keys()
            .copied()
            .map(|id| (id, BTreeSet::new()))
            .collect();
        let mut upstream = downstream.clone();
        let mut caller_jobs: BTreeMap<&str, BTreeSet<&str>> = workflows
            .keys()
            .copied()
            .map(|path| (path, BTreeSet::new()))
            .collect();
        for edge in &topology.edges {
            match edge {
                no_mistakes_workflow_topology::workflow_topology::model::WorkflowTopologyEdge::Needs(needs) => {
                    if let Some(set) = downstream.get_mut(needs.from.as_str()) {
                        set.insert(needs.to.as_str());
                    }
                    if let Some(set) = upstream.get_mut(needs.to.as_str()) {
                        set.insert(needs.from.as_str());
                    }
                }
                no_mistakes_workflow_topology::workflow_topology::model::WorkflowTopologyEdge::Calls(call)
                    if call.local =>
                {
                    if let Some(to) = call.to.as_deref() {
                        if let Some(set) = caller_jobs.get_mut(to) {
                            set.insert(call.from.as_str());
                        }
                    }
                }
                _ => {}
            }
        }
        Self {
            jobs,
            workflows,
            downstream,
            upstream,
            caller_jobs,
        }
    }

    pub(super) fn direct_downstream(&self, job: &str) -> Vec<&str> {
        sorted(self.downstream.get(job))
    }

    pub(super) fn transitive_downstream(&self, job: &str) -> Vec<&str> {
        let mut visited = BTreeSet::new();
        let mut pending: Vec<&str> = self.direct_downstream(job);
        while let Some(current) = pending.pop() {
            if current == job || !visited.insert(current) {
                continue;
            }
            pending.extend(self.direct_downstream(current));
        }
        visited.into_iter().collect()
    }

    pub(super) fn direct_upstream(&self, job: &str) -> Vec<&str> {
        sorted(self.upstream.get(job))
    }

    pub(super) fn direct_caller_jobs(&self, workflow: &str) -> Vec<&str> {
        sorted(self.caller_jobs.get(workflow))
    }
}

fn sorted<'a>(set: Option<&BTreeSet<&'a str>>) -> Vec<&'a str> {
    set.map(|values| values.iter().copied().collect())
        .unwrap_or_default()
}

pub(super) fn lint(
    topology: &WorkflowTopology,
    opts: &Options,
    concurrency: &BTreeMap<String, CompiledIntent>,
    availability: &MergeAvailability<'_>,
) -> Vec<LocatedFinding> {
    let index = Index::new(topology);
    let mut findings = Vec::new();
    if !opts.job_inventory.is_empty() {
        findings.extend(inventory(topology, opts, availability));
    }
    findings.extend(job_presence(&index, opts, availability));
    findings.extend(super::evaluate_secrets_inherit::lint(topology, opts));
    findings.extend(super::evaluate_graph::lint(
        topology,
        &index,
        opts,
        availability,
    ));
    findings.extend(super::evaluate_steps::lint(
        topology,
        &index,
        opts,
        availability,
    ));
    findings.extend(super::evaluate_concurrency::lint(
        topology,
        concurrency,
        availability,
    ));
    if opts.forbid_reusable_workflow_concurrency {
        findings.extend(super::evaluate_concurrency::lint_reusable_workflows(
            topology,
        ));
    }
    if opts.forbid_concurrency_group_collisions {
        findings.extend(super::evaluate_collisions::lint(topology));
    }
    findings.extend(super::evaluate_activity_types::lint(topology, opts));
    findings.extend(super::evaluate_forbidden_events::lint(topology, opts));
    findings
}
