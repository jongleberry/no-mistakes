use super::coverage::output_key;
use super::CatalogSupplement;
use crate::catalog::{build, from_state::format_relation_key, snapshot::Snapshot, CatalogCoverage};
use anyhow::{ensure, Result};
use no_mistakes_postgres_sql::{SchemaCoverageCategory, SchemaState};
use std::collections::{BTreeMap, BTreeSet};

pub(super) fn merge(
    state: &SchemaState,
    schema: Option<&str>,
    reference: String,
    mut source: Snapshot,
    locations: crate::catalog::locations::CatalogLocations,
) -> Result<CatalogSupplement> {
    ensure!(
        source.coverage == CatalogCoverage::Complete
            && schema.is_none_or(|expected| source.schema.as_deref() == Some(expected)),
        "schema catalog {reference} has incompatible coverage or schema scope; regenerate it with `no-mistakes postgres catalog`"
    );
    // Validate the entire supplied projection before a conflict policy can hide any row.
    build::from_snapshot(&reference, source.clone())?;
    let scope = source.schema.clone();
    let schema = schema.or_else(|| {
        scope.as_deref().filter(|selected| {
            state
                .relations
                .values()
                .all(|relation| relation.temporary || relation.schema == *selected)
        })
    });
    if let Some(observed) = scope.as_deref().filter(|_| schema.is_none()) {
        for table in source.tables.values_mut() {
            if let Some(parent) = &mut table.partition_of {
                *parent = output_key(parent, Some(observed), None);
            }
            for parent in &mut table.inherited_from {
                *parent = output_key(parent, Some(observed), None);
            }
            for foreign_key in table.foreign_keys.values_mut() {
                foreign_key.referenced_table =
                    output_key(&foreign_key.referenced_table, Some(observed), None);
            }
        }
        source.functions = source
            .functions
            .into_iter()
            .map(|(key, value)| {
                (
                    format!(
                        "{}.{key}",
                        no_mistakes_postgres_sql::idents::pg_quote_ident(observed)
                    ),
                    value,
                )
            })
            .collect();
    }
    let observed_index_tables = source
        .tables
        .keys()
        .map(|key| output_key(key, scope.as_deref(), schema))
        .collect::<BTreeSet<_>>();
    let mut sql = super::static_snapshot(state, schema);
    let mut conflicts = Vec::new();
    let mut skipped_objects = super::skip::SkippedObjects::default();
    let mut database_conflicts = BTreeMap::new();
    let mut database_views = BTreeMap::new();
    let mut resolved = BTreeMap::new();
    let mut database_index_tables = BTreeSet::new();
    let mut coverage = super::coverage_state::SupplementCoverage::new(&source, schema);
    let database_complete_categories =
        super::coverage::database(state, &sql, &source, scope.as_deref());
    for ((schema, name), relation) in &state.relations {
        let key = format_relation_key(schema, name, sql.schema.as_deref());
        if scope.as_deref().is_some_and(|selected| schema != selected) {
            if sql.tables.contains_key(&key) {
                coverage.record_out_of_scope(relation);
            }
            continue;
        }
        let observed_key = format_relation_key(schema, name, scope.as_deref());
        let Some(baseline) = sql.tables.get_mut(&key) else {
            continue;
        };
        let start = conflicts.len();
        let candidate = source.tables.remove(&observed_key);
        let view = source.views.remove(&observed_key);
        let omitted_partition_leaf = candidate.is_none()
            && view.is_none()
            && super::table::catalog_omits_partition_leaf(relation);
        let available = super::table::merge(
            relation,
            baseline,
            candidate.as_ref(),
            view.as_ref(),
            &mut conflicts,
        );
        if available.contains(&SchemaCoverageCategory::Indexes)
            && !conflicts[start..]
                .iter()
                .any(|conflict| conflict.category == Some(SchemaCoverageCategory::Indexes))
        {
            database_index_tables.insert(key.clone());
        }
        resolved.insert((schema.clone(), name.clone()), available.clone());
        if conflicts.len() != start {
            skipped_objects.record(&key, &conflicts[start..]);
            database_conflicts.insert(key.clone(), candidate.clone());
            if let Some(view) = view.as_ref() {
                database_views.insert(key.clone(), view.clone());
            }
        }
        if !omitted_partition_leaf {
            coverage.record_in_scope(
                &key,
                relation,
                candidate.is_some() || view.is_some(),
                &available,
                skipped_objects.contains_table(&key),
            );
        }
    }
    database_conflicts.extend(super::drops::reconcile(
        state,
        &sql,
        &mut source,
        &mut conflicts,
    ));
    for (key, table) in &source.tables {
        database_index_tables.insert(output_key(key, scope.as_deref(), schema));
        coverage.record_catalog_only(table);
    }
    sql.tables.extend(
        source
            .tables
            .into_iter()
            .map(|(key, table)| (output_key(&key, scope.as_deref(), schema), table)),
    );
    sql.functions = source.functions;
    sql.enums = source.enums;
    sql.views = source
        .views
        .into_iter()
        .map(|(key, view)| (output_key(&key, scope.as_deref(), schema), view))
        .collect();
    sql.search_path_evidence = source.search_path_evidence;
    sql.current_database = source.current_database;
    let initial_observed_untargeted = coverage.initial_observed_untargeted.clone();
    let mut result = CatalogSupplement {
        conflicts,
        reference,
        database_conflicts: sql.clone(),
        sql,
        skipped_objects,
        resolved,
        observed_untargeted: coverage.observed_untargeted,
        locations,
        complete_categories: coverage.complete,
        observed_complete_categories: coverage.observed_complete,
        skip_complete_categories: coverage.skip_complete,
        uncatalogued_tables: coverage.uncatalogued_tables,
        database_complete_categories,
        database_index_tables,
        complete_database_projection_index_state: false,
    };
    for (key, candidate) in database_conflicts {
        if let Some(candidate) = candidate {
            result.database_conflicts.tables.insert(key, candidate);
        } else {
            result.database_conflicts.tables.remove(&key);
        }
    }
    result.database_conflicts.views.extend(database_views);
    result.complete_database_projection_index_state = result
        .database_conflicts
        .tables
        .keys()
        .all(|key| observed_index_tables.contains(key));
    let sql_schema = result.sql.schema.clone();
    super::coverage_state::SupplementCoverage::finish_opaque(
        &initial_observed_untargeted,
        state,
        &mut result,
        sql_schema.as_deref(),
    );
    result.sql.coverage = super::coverage::level(&result.complete_categories);
    result.database_conflicts.coverage =
        super::coverage::level(&result.database_complete_categories);
    Ok(result)
}
