use super::RULE_ID;
use crate::config::v2::schema::{NoMistakesConfig, RuleDef};
use anyhow::Result;
use no_mistakes_postgres_rules::held_client::options::{compile_options, Options};

/// Collect checkout candidates once for all configured held-client rule instances.
pub fn checkout_methods(config: &NoMistakesConfig) -> std::sync::Arc<[String]> {
    config
        .rule_applications(RULE_ID)
        .iter()
        .flat_map(|rule| rule.rule_options::<Options>().checkout_methods)
        .collect()
}

pub(crate) fn validate_options(rule: &RuleDef) -> Result<()> {
    let options = rule.strict_rule_options::<Options>()?;
    compile_options(&options).map(drop)
}
