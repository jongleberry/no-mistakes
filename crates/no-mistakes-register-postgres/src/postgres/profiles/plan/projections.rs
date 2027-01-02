use super::{configure_body_bounds, sql_patterns, NoMistakesConfig, Result};

pub(super) fn configure(
    config: &NoMistakesConfig,
    plan: &mut no_mistakes_core::codebase::check_facts::CheckFactPlan,
) -> Result<()> {
    plan.postgres_catalog_usage |= catalog_usage_requested(config);
    plan.postgres_schema |= plan.postgres_catalog_usage;
    let source_shapes = config
        .rule_applications("postgres-table-shape")
        .into_iter()
        .any(crate::postgres_table_shape::source_mode);
    plan.postgres_schema |= source_shapes;
    if plan.postgres_catalog_usage || source_shapes {
        plan.postgres_sql_include
            .extend(sql_patterns(config, &["postgres-table-shape"])?);
    }
    let trigger_patterns = trigger_sql_patterns(config)?;
    plan.postgres_schema |= !trigger_patterns.is_empty();
    plan.postgres_sql_include.extend(trigger_patterns);
    plan.postgres_lock_inventory |= config.rule_configured("postgres-lock-inventory")
        || config.rule_configured("postgres-lock-reason")
        || guard_locks_requested(config);
    plan.postgres_lock_reason |= config.rule_configured("postgres-lock-reason");
    if catalog_sql_requested(config) {
        plan.postgres_schema = true;
        plan.postgres_sql_include
            .extend(sql_patterns(config, &["postgres-catalog-counts"])?);
    }
    plan.postgres_query_complexity |= query_complexity_requested(config);
    plan.postgres_embedded_query_complexity |= embedded_query_complexity_requested(config)?;
    plan.postgres_sql_failure_lines |= sql_failure_lines_requested(config);
    plan.postgres_grouping |= grouping_requested(config);
    plan.postgres_bounds |= !config
        .rule_applications("postgres-bounded-statements")
        .is_empty();
    configure_body_bounds(config, plan);
    plan.postgres_resolved_queries |= resolved_queries_requested(config);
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
        .any(|rule| {
            no_mistakes_core::codebase::rules::postgres_catalog_counts::sql_shapes_requested(rule)
        })
}

pub(crate) fn guard_locks_requested(config: &NoMistakesConfig) -> bool {
    config
        .rule_applications("postgres-lock-written-rows-only")
        .iter()
        .any(|rule| {
            rule.options
                .get("checks")
                .and_then(|checks| checks.get("guard-exists-lock"))
                .and_then(|mode| mode.as_str())
                .is_some_and(|mode| mode != "ignore")
        })
}

pub(crate) fn embedded_query_complexity_requested(config: &NoMistakesConfig) -> Result<bool> {
    for rule in config.rule_applications("postgres-catalog-counts") {
        if !no_mistakes_core::codebase::rules::postgres_catalog_counts::sql_complexity_shapes_requested(rule) {
            continue;
        }
        let options: super::super::EmbeddedSqlRuleOptions = rule.try_rule_options()?;
        let profile = super::super::collect::embedded_profile("postgres-catalog-counts", &options);
        if super::super::collect::catalog_counts_scans_embedded(rule, &profile) {
            return Ok(true);
        }
    }
    Ok(false)
}

pub(crate) fn sql_failure_lines_requested(config: &NoMistakesConfig) -> bool {
    config
        .rule_applications("postgres-catalog-counts")
        .iter()
        .any(|rule| {
            no_mistakes_core::codebase::rules::postgres_catalog_counts::sql_failure_lines_requested(
                rule,
            )
        })
}

pub(crate) fn query_complexity_requested(config: &NoMistakesConfig) -> bool {
    config
        .rule_applications("postgres-catalog-counts")
        .iter()
        .any(|rule| {
            no_mistakes_core::codebase::rules::postgres_catalog_counts::sql_complexity_shapes_requested(rule)
        })
        || config
            .rule_applications("postgres-sql-statement-policy")
            .iter()
            .any(|rule| {
                rule.options
                    .get("planEvidence")
                    .is_some_and(|value| value.is_mapping())
            })
}

pub(in crate::postgres::profiles) fn offset_fragments_requested(config: &NoMistakesConfig) -> bool {
    config
        .rule_applications("postgres-no-offset")
        .iter()
        .any(|rule| {
            config
                .effective_rule_analysis(rule)
                .is_ok_and(|analysis| analysis.effort != no_mistakes_core::config::v2::Effort::Low)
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
                    .and_then(|value| value.as_str())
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
                .and_then(|value| value.as_str())
                .is_some_and(|path| !path.trim().is_empty())
        })
}

#[cfg(test)]
mod tests;

pub(crate) fn catalog_usage_requested(config: &NoMistakesConfig) -> bool {
    config
        .rule_applications("postgres-table-shape")
        .iter()
        .any(|rule| {
            ["reportUnreferencedObjects", "reportWriteOnlyColumns"]
                .into_iter()
                .any(|option| {
                    rule.options.get(option).and_then(|value| value.as_bool()) == Some(true)
                })
        })
}

pub(in crate::postgres::profiles) fn trigger_sql_patterns(
    config: &NoMistakesConfig,
) -> Result<Vec<String>> {
    super::super::sql_include::sql_patterns(config, &["postgres-lock-written-rows-only"])
}

pub(crate) fn resolved_queries_requested(config: &NoMistakesConfig) -> bool {
    config
        .rule_applications("postgres-required-predicates")
        .iter()
        .any(|rule| rule.options.get("requireMatches").is_some())
}
