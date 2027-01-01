use crate::config::v2::schema::NoMistakesConfig;
use std::sync::Arc;

pub const RULE_ID: &str = "postgres-held-client-imported-calls";

pub fn checkout_methods(config: &NoMistakesConfig) -> Arc<[String]> {
    (super::rule_set::postgres().held_client.checkout_methods)(config)
}

pub fn factory_end_groups(config: &NoMistakesConfig) -> Arc<[Arc<[String]>]> {
    (super::rule_set::postgres().held_client.factory_end_groups)(config)
}

pub(super) fn fallback_checkout_methods(_config: &NoMistakesConfig) -> Arc<[String]> {
    Arc::from([])
}

pub(super) fn fallback_factory_end_groups(_config: &NoMistakesConfig) -> Arc<[Arc<[String]>]> {
    Arc::from([])
}
