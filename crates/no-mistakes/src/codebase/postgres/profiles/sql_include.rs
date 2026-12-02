use super::NoMistakesConfig;
use anyhow::Result;
use serde::Deserialize;

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct SqlOptions {
    pub(super) sql_include: Vec<String>,
    #[serde(default)]
    pub(super) sql_include_locked: bool,
}

pub(super) fn sql_patterns(config: &NoMistakesConfig, rule_ids: &[&str]) -> Result<Vec<String>> {
    let mut patterns = Vec::new();
    for id in rule_ids {
        // Trigger SQL selection is owned by trigger_sql_patterns.
        if matches!(
            *id,
            "postgres-no-test-state-mutation" | "postgres-lock-written-rows-only"
        ) {
            continue;
        }
        for rule in config.rule_applications(id) {
            if *id == "postgres-catalog-counts"
                && !crate::codebase::rules::postgres_catalog_counts::sql_shapes_requested(rule)
            {
                continue;
            }
            let options: SqlOptions = rule.try_rule_options()?;
            patterns.extend(crate::codebase::postgres::profile_sql_include(
                id,
                options.sql_include,
                options.sql_include_locked,
            ));
        }
    }
    patterns.sort();
    patterns.dedup();
    Ok(patterns)
}
