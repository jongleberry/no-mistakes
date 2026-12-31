use super::{applications, migration_scope, RuleInput};
use crate::codebase::check_facts::CheckFactPlan;
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;

pub fn configure_catalog_supplement_plan(
    config: &NoMistakesConfig,
    plan: &mut CheckFactPlan,
    live_catalog: bool,
) -> Result<()> {
    let mut supplemental_paths = std::collections::BTreeSet::new();
    let mut legacy_paths = std::collections::BTreeSet::new();
    for (_, rule) in applications(config) {
        let input: RuleInput = rule.try_rule_options()?;
        let patterns = migration_scope(config, rule, &input);
        let replay = !patterns.is_empty() || super::super::django::configured(config, rule);
        if !input.uses_catalog(&rule.rule, true, replay) {
            continue;
        }
        if live_catalog || replay {
            plan.postgres_grouping |= rule.rule == "postgres-grouping-not-aggregation";
            plan.postgres_view_uses |= rule.rule == "postgres-no-duplicate-keyed-lookups";
        }
        if !input.schema_catalog_path.trim().is_empty() {
            let path = no_mistakes_invocation::RepoPath::slash_os_display(
                &crate::codebase::postgres::normalize_schema_catalog_path(
                    input.schema_catalog_path.trim(),
                )?,
            );
            if !replay {
                legacy_paths.insert(path);
            } else {
                supplemental_paths.insert(path);
            }
        }
        plan.postgres_schema |= !patterns.is_empty();
        plan.postgres_sql_include.extend(patterns);
    }
    plan.postgres_schema_catalog_paths
        .retain(|path| !supplemental_paths.contains(path) || legacy_paths.contains(path));
    plan.postgres_sql_include.sort();
    plan.postgres_sql_include.dedup();
    Ok(())
}
