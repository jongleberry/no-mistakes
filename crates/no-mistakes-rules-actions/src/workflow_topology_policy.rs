use anyhow::Result;
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_workflow_topology::workflow_topology::artifact_types::ArtifactMatchKind;
use serde::Deserialize;

mod call_bindings_map;
mod call_bindings_yaml;
mod concurrency_compile;
mod concurrency_scope;
mod evaluate;
mod evaluate_activity_types;
mod evaluate_call_bindings;
mod evaluate_collisions;
mod evaluate_concurrency;
mod evaluate_forbidden_events;
mod evaluate_graph;
mod evaluate_secrets_inherit;
mod evaluate_steps;
mod job_inventory;
mod merge_availability;
mod options;
pub mod secret_inventory;
mod validate;

pub use options::Options;

pub use no_mistakes_actions_engine::ids::WORKFLOW_TOPOLOGY_POLICY as RULE_ID;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct ForbiddenActivityTypes {
    pub(crate) types: Vec<String>,
    pub(crate) events: Option<Vec<String>>,
}

#[derive(Deserialize, Default, Clone)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct ArtifactEdgeRule {
    pub(crate) from: String,
    pub(crate) to: String,
    pub(crate) name: String,
    #[serde(rename = "match")]
    pub(crate) match_kind: Option<ArtifactMatchKind>,
}

#[derive(Deserialize, Default, Clone)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct StepOrderRule {
    pub(crate) job_id: String,
    pub(crate) steps: Vec<StepSelector>,
}

#[derive(Deserialize, Default, Clone)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct StepSelector {
    pub(crate) id: Option<String>,
    pub(crate) uses: Option<String>,
    pub(crate) name: Option<String>,
}

#[derive(Clone, Copy)]
pub(super) enum FindingOwner<'a> {
    Workflow(&'a str),
    Job(&'a str),
}

pub struct LocatedFinding {
    pub finding: RuleFinding,
    pub path: no_mistakes_rule_kernel::validate_options::ConfigPath,
    pub fallback_path: Option<no_mistakes_rule_kernel::validate_options::ConfigPath>,
    /// The option and key of the policy entry that the finding is about.
    pub config_entry: Option<(&'static str, String)>,
}

impl LocatedFinding {
    /// Adds what to do about it. The target keeps only the fact, so a baseline row covers
    /// that fact and survives a new wording of the advice.
    pub(super) fn with_advice(mut self, advice: &str) -> Self {
        self.finding.message.push_str(advice);
        self
    }
}

pub(super) fn finding(owner: FindingOwner<'_>, message: String) -> LocatedFinding {
    let (file, job) = match owner {
        FindingOwner::Workflow(file) => (file, None),
        FindingOwner::Job(id) => id
            .rsplit_once('#')
            .map_or((id, None), |(file, key)| (file, Some(key.to_owned()))),
    };
    LocatedFinding {
        finding: RuleFinding {
            causes: Vec::new(),
            uncovered_lines: Vec::new(),
            rule: RULE_ID.to_string(),
            file: file.to_string(),
            line: 1,
            target: Some(message.clone()),
            message,
            import: None,
        },
        path: job.map_or_else(
            no_mistakes_rule_kernel::validate_options::ConfigPath::default,
            |job| {
                no_mistakes_rule_kernel::validate_options::ConfigPath::default()
                    .key("jobs")
                    .key(job)
            },
        ),
        fallback_path: None,
        config_entry: None,
    }
}

/// A finding on a policy entry: the text to change is in the config, not in the workflow.
pub(super) fn entry_finding(
    option: &'static str,
    key: &str,
    fact: String,
    advice: &str,
) -> LocatedFinding {
    let mut located = workflow_finding(key, fact).with_advice(advice);
    located.config_entry = Some((option, key.to_string()));
    located
}

pub(super) fn workflow_finding(owner: &str, message: String) -> LocatedFinding {
    finding(FindingOwner::Workflow(owner), message)
}

pub(super) fn job_finding(owner: &str, message: String) -> LocatedFinding {
    finding(FindingOwner::Job(owner), message)
}

pub fn validate_options(opts: &Options) -> Result<()> {
    validate::selectors(opts)?;
    concurrency_compile::compile(&opts.concurrency_policy)?;
    opts.secret_inventory
        .as_ref()
        .map(|options| options.compile())
        .transpose()?;
    Ok(())
}

pub fn evaluate(
    topology: &no_mistakes_workflow_topology::workflow_topology::model::WorkflowTopology,
    options: &Options,
    availability: &MergeAvailability,
) -> Result<Vec<LocatedFinding>> {
    let concurrency = concurrency_compile::compile(&options.concurrency_policy)?;
    Ok(evaluate::lint(
        topology,
        options,
        &concurrency,
        availability,
    ))
}

pub use evaluate_call_bindings::{lint as evaluate_call_bindings, CallBindingOutput};
pub use merge_availability::MergeAvailability;
