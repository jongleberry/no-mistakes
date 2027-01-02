use super::prepare_requests::{
    dml_facts_requested, fragments_requested, location_flags, prepare_low_sql_plan,
    query_shape_facts, schema_facts_requested,
};
use super::{
    configured_embedded_sql_options_with_annotation, configured_schema_catalog_paths, sql_patterns,
    Arc, NoMistakesConfig, Path, PathBuf, Result, PREPARED_EMBEDDED_SQL_RULE_IDS,
};

#[doc(hidden)]
pub fn prepare_rule_sql_facts(
    root: &Path,
    files: &[PathBuf],
    sources: Arc<no_mistakes_core::codebase::ts_source::SourceStore>,
    config: &NoMistakesConfig,
    rule_ids: &[&str],
) -> Result<no_mistakes_core::codebase::check_facts::CheckFactMap> {
    let dml_ids: Vec<_> = rule_ids
        .iter()
        .copied()
        .filter(|id| PREPARED_EMBEDDED_SQL_RULE_IDS.contains(id))
        .collect();
    let (profiles, annotation_profiles, embedded_sql_rule_ids) =
        configured_embedded_sql_options_with_annotation(config, &dml_ids)?;
    let evaluated_annotation = !annotation_profiles.is_empty();
    let head_calls_only = super::plan::head_calls_only_profiles(
        &profiles,
        &annotation_profiles,
        &embedded_sql_rule_ids,
    );
    let low_annotation = rule_ids.contains(&"postgres-require-query-annotation")
        && super::annotation_effort::low_requested(config)?;
    let migration_plan = standalone_catalog_plan(config, rule_ids)?;
    let mut patterns = sql_patterns(config, rule_ids)?;
    patterns.extend(migration_plan.postgres_sql_include);
    patterns.sort();
    patterns.dedup();
    let trigger_schema = rule_ids.contains(&"postgres-lock-written-rows-only")
        && !super::plan::trigger_sql_patterns(config)?.is_empty();
    let lock_inventory_helpers = lock_helper_paths(root, files, config, rule_ids)?;
    let low_plan = prepare_low_sql_plan(root, config, rule_ids)?;
    let low_sql = low_plan.is_some();
    let mut raw_sql_plan = no_mistakes_core::codebase::check_facts::CheckFactPlan::default();
    if rule_ids.contains(&"postgres-sql-statement-policy") {
        crate::postgres::raw_sql_literals::configure_scans(root, config, &mut raw_sql_plan)?;
    }
    let has_raw_sql = !raw_sql_plan.postgres_raw_sql_literal_scans.is_empty();
    let mut selected = if profiles.is_empty() && !low_sql && !has_raw_sql {
        crate::postgres::postgres_sql_paths(
            root,
            files,
            &crate::postgres::PostgresSchemaOptions {
                sql_include: patterns.clone(),
            },
        )
        .map_err(|error| anyhow::anyhow!("{} option sqlInclude: {error}", rule_ids.join(", ")))?
    } else {
        files.to_vec()
    };
    selected.extend(lock_inventory_helpers.iter().cloned());
    selected.sort();
    selected.dedup();
    let low_plan = low_plan.unwrap_or_default();
    let (exact_locations, conflict_locations, general_locations) = location_flags(rule_ids);
    let (query_complexity, embedded_query_complexity, sql_failure_lines) =
        query_shape_facts(config, rule_ids)?;
    let mut fact_plan = no_mistakes_core::codebase::check_facts::CheckFactPlan {
        raw_source: low_plan.raw_source,
        sql_identifier_profiles: low_plan.sql_identifier_profiles,
        postgres_schema: migration_plan.postgres_schema
            || trigger_schema
            || schema_facts_requested(rule_ids),
        postgres_dml: dml_facts_requested(
            config,
            rule_ids,
            &dml_ids,
            !patterns.is_empty(),
            low_sql,
            !profiles.is_empty(),
        ),
        postgres_variants: evaluated_annotation
            || dml_ids.iter().any(|id| {
                matches!(
                    *id,
                    "postgres-lock-ordering"
                        | "postgres-conflict-ordering"
                        | "postgres-lock-written-rows-only"
                )
            }),
        postgres_exact_locations: exact_locations || has_raw_sql,
        postgres_conflict_locations: conflict_locations,
        postgres_general_locations: general_locations,
        postgres_query_complexity: query_complexity,
        postgres_embedded_query_complexity: embedded_query_complexity,
        postgres_sql_failure_lines: sql_failure_lines,
        postgres_bounds: rule_ids.contains(&"postgres-bounded-statements"),
        postgres_body_bounds: rule_ids.contains(&"postgres-bounded-statements")
            && super::plan::body_bounds_requested(config),
        postgres_lock_inventory: rule_ids.contains(&"postgres-lock-inventory")
            || rule_ids.contains(&"postgres-lock-reason")
            || super::plan::guard_locks_requested(config),
        postgres_lock_reason: rule_ids.contains(&"postgres-lock-reason"),
        postgres_json_writes: json_relation_id_key_requested(config, rule_ids),
        postgres_duplicate_keyed_lookups: rule_ids.contains(&"postgres-no-duplicate-keyed-lookups"),
        postgres_view_uses: rule_ids.contains(&"postgres-no-duplicate-keyed-lookups")
            && super::plan::projections::view_uses_requested(config),
        postgres_grouping: rule_ids.contains(&"postgres-grouping-not-aggregation")
            && super::plan::grouping_requested(config),
        postgres_catalog_usage: rule_ids.contains(&"postgres-table-shape")
            && super::plan::projections::catalog_usage_requested(config),
        postgres_resolved_queries: rule_ids.contains(&"postgres-required-predicates")
            && super::plan::projections::resolved_queries_requested(config),
        postgres_index_probes: rule_ids.contains(&"postgres-required-predicates"),
        postgres_fragments: fragments_requested(config, rule_ids),
        postgres_sql_include: patterns,
        postgres_write_sql_include: generated_column_write_patterns(config, rule_ids)?,
        query_annotation: evaluated_annotation,
        query_annotation_heads: low_annotation,
        query_annotation_options: rule_ids
            .contains(&"postgres-require-query-annotation")
            .then_some(annotation_profiles),
        embedded_sql: !profiles.is_empty(),
        embedded_sql_options: profiles,
        embedded_sql_head_calls_only: head_calls_only,
        embedded_sql_rule_ids,
        postgres_raw_sql_literal_scans: raw_sql_plan.postgres_raw_sql_literal_scans,
        postgres_schema_catalog_paths: migration_plan.postgres_schema_catalog_paths,
        ..Default::default()
    };
    fact_plan.require_call_site_paths(&lock_inventory_helpers);
    Ok(
        no_mistakes_core::codebase::check_facts::collect_check_facts_with_graph_files_playwright_and_sources(
            root,
            selected,
            Vec::new(),
            fact_plan,
            None,
            sources,
        ),
    )
}

fn json_relation_id_key_requested(config: &NoMistakesConfig, rule_ids: &[&str]) -> bool {
    rule_ids.contains(&"postgres-json-relation-ids")
        && config
            .rule_applications("postgres-json-relation-ids")
            .iter()
            .any(|rule| rule.options.get("idKeyPattern").is_some())
}

fn generated_column_write_patterns(
    config: &NoMistakesConfig,
    rule_ids: &[&str],
) -> Result<Vec<String>> {
    if rule_ids.contains(&"postgres-no-generated-column-writes") {
        super::plan::write_patterns(config)
    } else {
        Ok(Vec::new())
    }
}

fn standalone_catalog_plan(
    config: &NoMistakesConfig,
    rule_ids: &[&str],
) -> Result<no_mistakes_core::codebase::check_facts::CheckFactPlan> {
    let mut migration_plan = no_mistakes_core::codebase::check_facts::CheckFactPlan {
        postgres_schema_catalog_paths: configured_schema_catalog_paths(config, rule_ids)?,
        ..Default::default()
    };
    if rule_ids
        .iter()
        .any(|id| no_mistakes_core::codebase::rules::catalog_rule::uses_migration_objects(id))
    {
        super::super::configure_catalog_supplement_plan(config, &mut migration_plan, false)?;
    }
    Ok(migration_plan)
}

fn lock_helper_paths(
    root: &Path,
    files: &[PathBuf],
    config: &NoMistakesConfig,
    rule_ids: &[&str],
) -> Result<Vec<PathBuf>> {
    if rule_ids.iter().any(|id| {
        matches!(
            *id,
            "postgres-lock-inventory" | "postgres-lock-reason" | "postgres-lock-written-rows-only"
        )
    }) {
        super::helper_call_site_files(root, config, files)
    } else {
        Ok(Vec::new())
    }
}
