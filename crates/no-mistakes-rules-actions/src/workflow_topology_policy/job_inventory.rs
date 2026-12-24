use super::evaluate::Index;
use super::merge_availability::MergeAvailability;
use super::{entry_finding, job_finding, workflow_finding as finding, LocatedFinding, Options};
use no_mistakes_workflow_topology::workflow_topology::model::WorkflowTopology;
use std::collections::BTreeMap;

pub(super) fn inventory(
    topology: &WorkflowTopology,
    opts: &Options,
    availability: &MergeAvailability<'_>,
) -> Vec<LocatedFinding> {
    let mut findings = Vec::new();
    let mut actual = BTreeMap::new();
    for workflow in &topology.workflows {
        let keys: Vec<String> = workflow
            .job_ids
            .iter()
            .filter_map(|id| id.rsplit_once('#').map(|(_, key)| key.to_string()))
            .collect();
        actual.insert(workflow.path.clone(), keys);
    }
    for (path, keys) in &actual {
        match opts.job_inventory.get(path) {
            None => findings.push(finding(path, format!("workflow inventory missing: {path}"))),
            Some(expected) => {
                let mut expected = expected.clone();
                expected.sort();
                let mut got = keys.clone();
                got.sort();
                if expected != got
                    && (availability.inventory_known(path)
                        || got.iter().any(|key| expected.binary_search(key).is_err()))
                {
                    let mismatch = finding(
                        path,
                        format!(
                            "job inventory mismatch: {path}: expected {}, got {}",
                            expected.join(", "),
                            got.join(", ")
                        ),
                    );
                    findings.push(mismatch.with_advice(
                        "; if the workflow is right, update its `jobInventory` entry, otherwise restore its jobs",
                    ));
                }
            }
        }
    }
    for path in opts.job_inventory.keys() {
        if !actual.contains_key(path) {
            findings.push(entry_finding(
                "jobInventory",
                path,
                format!("workflow inventory stale: {path}"),
                "; no such workflow, so remove its jobInventory entry",
            ));
        }
    }
    findings
}

pub(super) fn job_presence(
    index: &Index<'_>,
    opts: &Options,
    availability: &MergeAvailability<'_>,
) -> Vec<LocatedFinding> {
    let mut findings = Vec::new();
    for id in &opts.required_jobs {
        if !index.jobs.contains_key(id.as_str()) && availability.job_membership_known(id) {
            findings.push(job_finding(id, format!("required job missing: {id}")));
        }
    }
    for id in &opts.forbidden_jobs {
        if index.jobs.contains_key(id.as_str()) {
            findings.push(job_finding(id, format!("forbidden job present: {id}")));
        }
    }
    findings
}
