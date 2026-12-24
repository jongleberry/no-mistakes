use super::{unique_exports, NoMistakesConfig};

pub fn queues_configured(config: &NoMistakesConfig) -> bool {
    !config.only_rules_selected
        && (queue_topology_configured(config) || queue_policy_enabled(config))
}

/// An empty list requires nothing, so it leaves its policy off.
fn queue_policy_enabled(config: &NoMistakesConfig) -> bool {
    let queues = &config.queues;
    queues.job_state_as_record.is_some()
        || queues
            .unbounded_job_retention
            .as_ref()
            .is_some_and(|policy| policy.is_enabled())
        || !queues.required_job_options.is_empty()
        || queues
            .required_job_options_by_queue
            .values()
            .chain(queues.single_flight.values())
            .any(|names| !names.is_empty())
}

/// Producer and worker globs opt into every queue finding. Without them only
/// the top-level policies that were switched on are reported.
pub(super) fn queue_topology_configured(config: &NoMistakesConfig) -> bool {
    config.projects.values().any(|project| {
        !project.queues.enqueue_globs().is_empty() || !project.queues.worker_globs().is_empty()
    })
}

pub fn unique_exports_configured(config: &NoMistakesConfig) -> bool {
    rule_configured(config, unique_exports::RULE_ID)
}

pub fn rule_configured(config: &NoMistakesConfig, rule_id: &str) -> bool {
    config.rule_configured(rule_id)
}
