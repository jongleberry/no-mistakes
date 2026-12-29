use crate::codebase::postgres::TrustedSqlTag;
use crate::config::v2::NoMistakesConfig;
use serde::Deserialize;

pub const RULE_ID: &str = "postgres-sql-fragment-escape";

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct TrustedTagOptions {
    trusted_sql_tags: Vec<TrustedSqlTag>,
}

#[doc(hidden)]
pub fn demands_analysis(config: &NoMistakesConfig) -> bool {
    config.rule_applications(RULE_ID).iter().any(|application| {
        application
            .try_rule_options::<TrustedTagOptions>()
            .map_or(true, |options| {
                options
                    .trusted_sql_tags
                    .iter()
                    .any(|tag| !tag.module.is_empty() && !tag.name.is_empty())
            })
    })
}
