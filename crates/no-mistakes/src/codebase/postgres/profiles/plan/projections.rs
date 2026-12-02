use super::*;

pub(super) fn configure(
    config: &NoMistakesConfig,
    plan: &mut crate::codebase::check_facts::CheckFactPlan,
) -> Result<()> {
    plan.postgres_catalog_usage |= catalog_usage_requested(config);
    plan.postgres_schema |= plan.postgres_catalog_usage;
    if plan.postgres_catalog_usage {
        plan.postgres_sql_include
            .extend(sql_patterns(config, &["postgres-table-shape"])?);
    }
    let trigger_patterns = trigger_sql_patterns(config)?;
    plan.postgres_schema |= !trigger_patterns.is_empty();
    plan.postgres_sql_include.extend(trigger_patterns);
    plan.postgres_lock_inventory |= config.rule_configured("postgres-lock-inventory")
        || config.rule_configured("postgres-lock-reason");
    if catalog_sql_requested(config) {
        plan.postgres_schema = true;
        plan.postgres_sql_include
            .extend(sql_patterns(config, &["postgres-catalog-counts"])?);
    }
    plan.postgres_query_complexity |= query_complexity_requested(config);
    plan.postgres_sql_failure_lines |= sql_failure_lines_requested(config);
    plan.postgres_grouping |= grouping_requested(config);
    plan.postgres_bounds |= !config
        .rule_applications("postgres-bounded-statements")
        .is_empty();
    configure_body_bounds(config, plan);
    plan.postgres_index_probes |= !config
        .rule_applications("postgres-required-predicates")
        .is_empty();
    plan.postgres_json_writes |= config
        .rule_applications("postgres-json-relation-ids")
        .iter()
        .any(|rule| rule.options.get("idKeyPattern").is_some());
    plan.postgres_duplicate_keyed_lookups |= !config
        .rule_applications("postgres-no-duplicate-keyed-lookups")
        .is_empty();
    plan.postgres_view_uses |= view_uses_requested(config);
    plan.postgres_fragments |= !config
        .rule_applications("postgres-sql-shape-policy")
        .is_empty()
        || offset_fragments_requested(config);
    Ok(())
}

fn catalog_sql_requested(config: &NoMistakesConfig) -> bool {
    config
        .rule_applications("postgres-catalog-counts")
        .iter()
        .any(|rule| crate::codebase::rules::postgres_catalog_counts::sql_shapes_requested(rule))
}

pub(crate) fn sql_failure_lines_requested(config: &NoMistakesConfig) -> bool {
    config
        .rule_applications("postgres-catalog-counts")
        .iter()
        .any(|rule| {
            crate::codebase::rules::postgres_catalog_counts::sql_failure_lines_requested(rule)
        })
}

pub(crate) fn query_complexity_requested(config: &NoMistakesConfig) -> bool {
    catalog_sql_requested(config)
        || config
            .rule_applications("postgres-sql-statement-policy")
            .iter()
            .any(|rule| {
                rule.options
                    .get("planEvidence")
                    .is_some_and(serde_yaml::Value::is_mapping)
            })
}

pub(in crate::codebase::postgres::profiles) fn offset_fragments_requested(
    config: &NoMistakesConfig,
) -> bool {
    config
        .rule_applications("postgres-no-offset")
        .iter()
        .any(|rule| {
            config
                .effective_rule_analysis(rule)
                .is_ok_and(|analysis| analysis.effort != crate::config::v2::Effort::Low)
        })
}

pub(crate) fn view_uses_requested(config: &NoMistakesConfig) -> bool {
    config
        .rule_applications("postgres-no-duplicate-keyed-lookups")
        .iter()
        .any(|rule| {
            rule.options
                .get("views")
                .is_some_and(|value| !value.is_null())
                || rule
                    .options
                    .get("schemaCatalogPath")
                    .and_then(serde_yaml::Value::as_str)
                    .is_some_and(|path| !path.trim().is_empty())
        })
}

pub(crate) fn grouping_requested(config: &NoMistakesConfig) -> bool {
    config
        .rule_applications("postgres-grouping-not-aggregation")
        .iter()
        .any(|rule| {
            rule.options
                .get("schemaCatalogPath")
                .and_then(serde_yaml::Value::as_str)
                .is_some_and(|path| !path.trim().is_empty())
        })
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;

pub(crate) fn catalog_usage_requested(config: &NoMistakesConfig) -> bool {
    config
        .rule_applications("postgres-table-shape")
        .iter()
        .any(|rule| {
            ["reportUnreferencedObjects", "reportWriteOnlyColumns"]
                .into_iter()
                .any(|option| {
                    rule.options
                        .get(option)
                        .and_then(serde_yaml::Value::as_bool)
                        == Some(true)
                })
        })
}

pub(in crate::codebase::postgres::profiles) fn trigger_sql_patterns(
    config: &NoMistakesConfig,
) -> Result<Vec<String>> {
    config
        .rule_applications("postgres-lock-written-rows-only")
        .into_iter()
        .filter(|rule| {
            matches!(
                rule.options
                    .get("checks")
                    .and_then(|checks| checks.get("row-lock-in-trigger-function"))
                    .and_then(serde_yaml::Value::as_str),
                Some("advise" | "fail")
            )
        })
        .try_fold(Vec::new(), |mut patterns, rule| {
            let options: super::super::sql_include::SqlOptions = rule.try_rule_options()?;
            patterns.extend(crate::codebase::postgres::effective_sql_include(
                &options.sql_include,
                options.sql_include_locked,
            ));
            Ok(patterns)
        })
}
