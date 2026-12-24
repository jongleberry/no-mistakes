use super::{unique_exports, NoMistakesConfig};

pub fn queues_configured(config: &NoMistakesConfig) -> bool {
    !config.only_rules_selected
        && config.projects.values().any(|project| {
            !project.queues.enqueue_globs().is_empty() || !project.queues.worker_globs().is_empty()
        })
}

pub fn unique_exports_configured(config: &NoMistakesConfig) -> bool {
    rule_configured(config, unique_exports::RULE_ID)
}

pub fn rule_configured(config: &NoMistakesConfig, rule_id: &str) -> bool {
    config.rule_configured(rule_id)
}
