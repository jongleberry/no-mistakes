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

pub(super) fn record_native_ratchet_scopes(
    root: &std::path::Path,
    config: &NoMistakesConfig,
    schema_rules: &[&str],
    dml_rules: &[&str],
    plan: &mut crate::codebase::check_facts::CheckFactPlan,
) -> Result<()> {
    if config.baseline_ratchet.is_none() {
        return Ok(());
    }
    let scopes = std::sync::Arc::make_mut(&mut plan.postgres_native_ratchet_scopes);
    for rules in [
        schema_rules,
        dml_rules,
        &["postgres-table-shape", "postgres-catalog-counts"][..],
    ] {
        scopes.extend(sql_ratchet_scopes(root, config, rules)?);
    }
    scopes.extend(super::plan::write_ratchet_scopes(root, config)?);
    Ok(())
}

fn sql_ratchet_scopes(
    root: &std::path::Path,
    config: &NoMistakesConfig,
    rule_ids: &[&str],
) -> Result<Vec<crate::codebase::postgres_analysis::scans::NativeSqlRatchetScope>> {
    let mut scopes = Vec::new();
    for id in rule_ids {
        if *id == "postgres-no-test-state-mutation" {
            continue;
        }
        for rule in config.rule_applications(id) {
            if *id == "postgres-catalog-counts"
                && !crate::codebase::rules::postgres_catalog_counts::sql_shapes_requested(rule)
            {
                continue;
            }
            let options: SqlOptions = rule.try_rule_options()?;
            let include = crate::codebase::postgres::profile_sql_include(
                id,
                options.sql_include,
                options.sql_include_locked,
            );
            if !include.is_empty() {
                scopes.extend(
                    crate::codebase::postgres_analysis::scans::NativeSqlRatchetScope::new(
                        id, &include, root, config, rule,
                    )?,
                );
            }
        }
    }
    Ok(scopes)
}
