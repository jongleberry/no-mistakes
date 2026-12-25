#[doc(hidden)]
pub fn rule_enabled(config: &crate::config::v2::NoMistakesConfig, rule_id: &str) -> bool {
    config.rule_execution_selects(rule_id) && config.rule_configured(rule_id)
}
