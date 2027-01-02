use super::{NoMistakesConfig, Path, Result};

pub(super) fn schema_facts_requested(rule_ids: &[&str]) -> bool {
    rule_ids.iter().any(|id| {
        !matches!(
            *id,
            "postgres-no-test-state-mutation"
                | "postgres-lock-inventory"
                | "postgres-lock-reason"
                | "postgres-sql-shape-policy"
                | "postgres-no-duplicate-keyed-lookups"
                | "postgres-require-query-annotation"
                | "postgres-lock-ordering"
                | "postgres-lock-written-rows-only"
                | "postgres-conflict-ordering"
        )
    })
}

pub(super) fn dml_facts_requested(
    config: &NoMistakesConfig,
    rule_ids: &[&str],
    dml_ids: &[&str],
    has_sql_files: bool,
    low_sql: bool,
    has_profiles: bool,
) -> bool {
    ["postgres-lock-inventory", "postgres-lock-reason"]
        .iter()
        .any(|id| rule_ids.contains(id) && !config.rule_applications(id).is_empty())
        || (has_sql_files
            && rule_ids.iter().any(|id| {
                matches!(
                    *id,
                    "postgres-no-duplicate-keyed-lookups" | "postgres-conflict-ordering"
                )
            }))
        || low_sql
        || (has_profiles
            && dml_ids.iter().any(|id| {
                !matches!(
                    *id,
                    "postgres-require-query-annotation" | "postgres-catalog-counts"
                )
            }))
}

pub(super) fn prepare_low_sql_plan(
    root: &Path,
    config: &NoMistakesConfig,
    rule_ids: &[&str],
) -> Result<Option<no_mistakes_core::codebase::check_facts::CheckFactPlan>> {
    let low_ids = [
        "postgres-no-offset",
        "postgres-explicit-columns",
        "postgres-required-predicates",
        "postgres-no-transformed-uuid-predicates",
        "postgres-no-test-state-mutation",
    ];
    let low_sql = low_ids.iter().any(|id| {
        rule_ids.contains(id)
            && config.rule_applications(id).iter().any(|rule| {
                config
                    .effective_rule_analysis(rule)
                    .is_ok_and(|policy| policy.effort == no_mistakes_core::config::v2::Effort::Low)
            })
    });
    if !low_sql {
        return Ok(None);
    }
    let mut scoped = config.clone();
    scoped.rules.retain(|rule| {
        low_ids.contains(&rule.rule.as_str()) && rule_ids.contains(&rule.rule.as_str())
    });
    let mut plan = no_mistakes_core::codebase::check_facts::CheckFactPlan::default();
    super::plan::configure_prepared_postgres_plan(root, &scoped, &mut plan)?;
    Ok(Some(plan))
}

pub(super) fn fragments_requested(config: &NoMistakesConfig, rule_ids: &[&str]) -> bool {
    rule_ids.contains(&"postgres-sql-shape-policy")
        || rule_ids.contains(&"postgres-no-offset")
            && super::plan::projections::offset_fragments_requested(config)
}

pub(super) fn location_flags(rule_ids: &[&str]) -> (bool, bool, bool) {
    let exact = rule_ids.contains(&"postgres-lock-ordering")
        || rule_ids.contains(&"postgres-lock-written-rows-only")
        || rule_ids.contains(&"postgres-lock-inventory")
        || rule_ids.contains(&"postgres-lock-reason");
    let conflict = rule_ids.contains(&"postgres-conflict-ordering");
    let general = rule_ids.iter().any(|id| {
        *id != "postgres-conflict-ordering" && super::PREPARED_EMBEDDED_SQL_RULE_IDS.contains(id)
    });
    (exact, conflict, general)
}

pub(super) fn query_shape_facts(
    config: &NoMistakesConfig,
    rule_ids: &[&str],
) -> Result<(bool, bool, bool)> {
    let catalog_counts = rule_ids.contains(&"postgres-catalog-counts");
    let query_complexity = rule_ids.iter().any(|id| {
        matches!(
            *id,
            "postgres-sql-statement-policy" | "postgres-catalog-counts"
        )
    }) && super::plan::query_complexity_requested(config);
    let embedded_query_complexity =
        catalog_counts && super::plan::embedded_query_complexity_requested(config)?;
    let sql_failure_lines = catalog_counts && super::plan::sql_failure_lines_requested(config);
    Ok((
        query_complexity,
        embedded_query_complexity,
        sql_failure_lines,
    ))
}
