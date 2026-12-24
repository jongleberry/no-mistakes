use super::{job_finding, LocatedFinding, Options};
use no_mistakes_rule_kernel::validate_options::ConfigPath;
use no_mistakes_workflow_topology::workflow_topology::model::{
    WorkflowCallSecretsBinding, WorkflowTopology, WorkflowTopologyEdge,
};

pub(super) fn lint(topology: &WorkflowTopology, options: &Options) -> Vec<LocatedFinding> {
    if !options.forbid_secrets_inherit {
        return Vec::new();
    }
    topology.edges.iter().filter_map(inherit_finding).collect()
}

/// Every such line reads the same, so the target names the job.
pub(super) fn inherited_secrets(call_from: &str) -> LocatedFinding {
    let mut finding = job_finding(call_from, "forbidden secrets: inherit".to_string())
        .with_advice("; map each secret explicitly on the reusable workflow call");
    finding.finding.target = Some(format!("forbidden secrets: inherit: {call_from}"));
    finding
}

fn inherit_finding(edge: &WorkflowTopologyEdge) -> Option<LocatedFinding> {
    let WorkflowTopologyEdge::Calls(call) = edge else {
        return None;
    };
    if !matches!(call.bindings.secrets, WorkflowCallSecretsBinding::Inherit) {
        return None;
    }
    let (_, job) = call.from.rsplit_once('#')?;
    let mut finding = inherited_secrets(&call.from);
    finding.path = ConfigPath::default().key("jobs").key(job).key("secrets");
    Some(finding)
}
