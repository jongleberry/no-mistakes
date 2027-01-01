use super::RULE_ID;
use anyhow::Result;
use no_mistakes_core::config::v2::schema::{NoMistakesConfig, RuleDef};
use no_mistakes_postgres_rules::held_client::options::{
    compile_options, normalize_end_methods, Options,
};
use std::sync::Arc;

/// Collect checkout candidates once for all configured held-client rule instances.
pub fn checkout_methods(config: &NoMistakesConfig) -> Arc<[String]> {
    config
        .rule_applications(RULE_ID)
        .iter()
        .flat_map(|rule| rule.rule_options::<Options>().checkout_methods)
        .collect()
}

/// Collect distinct normalized transaction-factory ending method sets for this run.
pub fn factory_end_groups(config: &NoMistakesConfig) -> Arc<[Arc<[String]>]> {
    let mut groups: Vec<Vec<String>> = config
        .rule_applications(RULE_ID)
        .iter()
        .flat_map(|rule| rule.rule_options::<Options>().transaction_factories)
        .filter_map(|entry| normalize_end_methods(RULE_ID, entry.end_methods.as_deref()).ok())
        .collect();
    groups.sort();
    groups.dedup();
    groups.into_iter().map(Arc::<[String]>::from).collect()
}

pub(crate) fn validate_options(rule: &RuleDef) -> Result<()> {
    let options = rule.strict_rule_options::<Options>()?;
    compile_options(&options).map(drop)
}

pub(super) fn add_workspace_entries<V: Clone>(
    entries: &mut no_mistakes_core::fx::FxHashMap<(String, String), V>,
    resolve: &dyn Fn(&str) -> Option<String>,
) {
    for ((module, export), slots) in entries.clone() {
        if let Some(file) = resolve(&module) {
            entries.entry((file, export)).or_insert(slots);
        }
    }
}
