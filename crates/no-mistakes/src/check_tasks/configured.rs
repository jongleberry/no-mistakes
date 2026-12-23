use super::{unique_exports, NoMistakesConfig};

pub fn queues_configured(config: &NoMistakesConfig) -> bool {
    !config.only_rules_selected
        && (queue_topology_configured(config)
            || config.queues.job_state_as_record.is_some()
            || config
                .queues
                .unbounded_job_retention
                .as_ref()
                .is_some_and(|policy| policy.is_enabled()))
}

/// Producer and worker globs opt into every queue finding. Without them only
/// the top-level policies that were switched on are reported.
pub(super) fn queue_topology_configured(config: &NoMistakesConfig) -> bool {
    config
        .projects
        .values()
        .any(|project| !project.queues.enqueues.is_empty() || !project.queues.workers.is_empty())
}

pub fn unique_exports_configured(config: &NoMistakesConfig) -> bool {
    rule_configured(config, unique_exports::RULE_ID)
}

pub fn rule_configured(config: &NoMistakesConfig, rule_id: &str) -> bool {
    config.rule_configured(rule_id)
}
