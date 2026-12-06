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
    let mut complete_categories = BTreeSet::from(SchemaCoverageCategory::ALL);
    let database_complete_categories =
        super::coverage::database(state, &sql, &source, scope.as_deref());
    for ((schema, name), relation) in &state.relations {
        if scope.as_deref().is_some_and(|selected| schema != selected) {
            continue;
        }
        let key = format_relation_key(schema, name, sql.schema.as_deref());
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
        if !omitted_partition_leaf {
            complete_categories.retain(|category| {
                if candidate.is_none() && view.is_none() {
                    super::coverage::replay(relation, *category)
                } else {
                    available.contains(category)
                }
            });
        }
        if available.contains(&SchemaCoverageCategory::Indexes)
            && !conflicts[start..]
                .iter()
                .any(|conflict| conflict.category == Some(SchemaCoverageCategory::Indexes))
        {
            database_index_tables.insert(key.clone());
        }
        resolved.insert((schema.clone(), name.clone()), available);
        if conflicts.len() != start {
            skipped_objects.record(&key, &conflicts[start..]);
            database_conflicts.insert(key.clone(), candidate);
            if let Some(view) = view {
                database_views.insert(key, view);
            }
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
        if table.columns.is_none() {
            complete_categories.remove(&SchemaCoverageCategory::Columns);
        }
        if table.row_security.is_none() {
            complete_categories.remove(&SchemaCoverageCategory::Rls);
        }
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
    let mut result = CatalogSupplement {
        conflicts,
        reference,
        database_conflicts: sql.clone(),
        sql,
        skipped_objects,
        resolved,
        locations,
        complete_categories,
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
    for statement in &state.opaque_statements {
        if super::coverage::opaque_in_scope(statement, schema)
            && !result.resolves_statement(statement)
        {
            for category in &statement.categories {
                result.complete_categories.remove(category);
            }
        }
    }
    result.sql.coverage = super::coverage::level(&result.complete_categories);
    result.database_conflicts.coverage =
        super::coverage::level(&result.database_complete_categories);
    Ok(result)
}

fn output_key(key: &str, observed_schema: Option<&str>, replay_schema: Option<&str>) -> String {
    if replay_schema.is_none() {
        if let Some(schema) = observed_schema {
            let (qualified, name) = crate::catalog::names::split_name(key);
            return format_relation_key(qualified.as_deref().unwrap_or(schema), &name, None);
        }
    }
    key.to_owned()
}
