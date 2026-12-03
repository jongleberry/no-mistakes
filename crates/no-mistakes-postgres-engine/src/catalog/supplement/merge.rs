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
    let observed_index_tables = source.tables.keys().cloned().collect::<BTreeSet<_>>();
    let mut sql = super::static_snapshot(state, scope.as_deref());
    let mut conflicts = Vec::new();
    let mut skipped_objects = super::skip::SkippedObjects::default();
    let mut database_conflicts = BTreeMap::new();
    let mut database_views = BTreeMap::new();
    let mut resolved = BTreeMap::new();
    let mut database_index_tables = BTreeSet::new();
    let mut complete_categories = BTreeSet::from(SchemaCoverageCategory::ALL);
    for ((schema, name), relation) in &state.relations {
        if scope.as_deref().is_some_and(|selected| schema != selected) {
            continue;
        }
        let key = format_relation_key(schema, name, scope.as_deref());
        let Some(baseline) = sql.tables.get_mut(&key) else {
            continue;
        };
        let start = conflicts.len();
        let candidate = source.tables.remove(&key);
        let view = source.views.remove(&key);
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
            complete_categories.retain(|category| available.contains(category));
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
    for (key, table) in &source.tables {
        database_index_tables.insert(key.clone());
        if table.row_security.is_none() {
            complete_categories.remove(&SchemaCoverageCategory::Rls);
        }
    }
    sql.tables.extend(source.tables);
    sql.functions = source.functions;
    sql.enums = source.enums;
    sql.views = source.views;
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
        if !result.resolves_statement(statement) {
            for category in &statement.categories {
                result.complete_categories.remove(category);
            }
        }
    }
    let coverage = if result.complete_categories.len() == SchemaCoverageCategory::ALL.len() {
        CatalogCoverage::Complete
    } else {
        CatalogCoverage::Partial
    };
    result.sql.coverage = coverage;
    result.database_conflicts.coverage = coverage;
    Ok(result)
}
