use super::CatalogSupplement;
use crate::catalog::{from_state::format_relation_key, snapshot::Snapshot};
use anyhow::Result;
use no_mistakes_postgres_sql::{SchemaCoverageCategory, SchemaRelationKind, SchemaState};
use std::collections::{BTreeMap, BTreeSet};

mod finalize;
mod prepare;
mod qualify;
mod views;

pub(super) fn merge(
    state: &SchemaState,
    schema: Option<&str>,
    reference: String,
    source: Snapshot,
    mut locations: crate::catalog::locations::CatalogLocations,
) -> Result<CatalogSupplement> {
    let prepared = prepare::prepare(state, schema, &reference, source, locations)?;
    let mut source = prepared.source;
    locations = prepared.locations;
    let scope = prepared.scope;
    let schema = prepared.schema.as_deref();
    let observed_index_tables = prepared.observed_index_tables;
    let parent_omitted_leaves = prepared.parent_omitted_leaves;
    let mut sql = super::static_snapshot(state, schema);
    let mut conflicts = Vec::new();
    let mut skipped_objects = super::skip::SkippedObjects::default();
    let mut database_conflicts = BTreeMap::new();
    let mut database_views = BTreeMap::new();
    let mut resolved = BTreeMap::new();
    let mut database_index_tables = BTreeSet::new();
    let mut coverage = super::coverage_state::SupplementCoverage::new(&source, schema);
    let observed_coverage = super::coverage::ObservedCoverage::from_snapshot(&source);
    let pg_catalog_relations = source
        .search_path_evidence
        .get("pg_catalog")
        .cloned()
        .flatten();
    for ((relation_schema, name), relation) in &state.relations {
        if schema.is_some_and(|selected| relation_schema != selected) {
            continue;
        }
        let key = format_relation_key(relation_schema, name, sql.schema.as_deref());
        if scope
            .as_deref()
            .is_some_and(|selected| relation_schema != selected)
        {
            if sql.tables.contains_key(&key) {
                coverage.record_out_of_scope(relation);
            }
            continue;
        }
        let observed_key = format_relation_key(relation_schema, name, scope.as_deref());
        let start = conflicts.len();
        let is_view = matches!(
            relation.kind,
            SchemaRelationKind::View | SchemaRelationKind::MaterializedView
        );
        let (available, observed, omitted_partition_leaf, table_override, view_override) =
            if is_view {
                let projected = sql.views.remove(&key);
                let merged = views::merge(
                    relation,
                    projected,
                    &mut source,
                    &observed_key,
                    pg_catalog_relations.as_ref(),
                    &mut conflicts,
                );
                if let Some(view) = merged.sql {
                    sql.views.insert(key.clone(), view);
                }
                let view_override = if merged.remove_database_view {
                    Some(None)
                } else {
                    merged.database_view.map(Some)
                };
                (
                    merged.available,
                    merged.observed,
                    false,
                    merged.database_table.map(Some),
                    view_override,
                )
            } else {
                let Some(baseline) = sql.tables.get_mut(&key) else {
                    continue;
                };
                let candidate = source.tables.remove(&observed_key);
                let view = source.views.remove(&observed_key);
                let parent_omits = relation
                    .partition_of
                    .as_ref()
                    .filter(|(ps, _)| scope.as_deref().is_none_or(|selected| ps == selected))
                    .and_then(|(ps, pn)| {
                        parent_omitted_leaves
                            .get(&format_relation_key(ps, pn, scope.as_deref()))
                            .copied()
                    });
                let omitted_partition_leaf = candidate.is_none()
                    && view.is_none()
                    && super::table::catalog_omits_partition_leaf(relation, parent_omits);
                let available = super::table::merge(
                    relation,
                    baseline,
                    candidate.as_ref(),
                    view.as_ref(),
                    scope.as_deref(),
                    parent_omits,
                    &mut conflicts,
                );
                (
                    available,
                    candidate.is_some() || view.is_some(),
                    omitted_partition_leaf,
                    Some(candidate.clone()),
                    view.clone().map(Some),
                )
            };
        if !is_view
            && observed
            && available.contains(&SchemaCoverageCategory::Indexes)
            && !conflicts[start..].iter().any(|conflict| {
                conflict.category == Some(SchemaCoverageCategory::Indexes)
                    || conflict.field == "relationKind"
            })
        {
            database_index_tables.insert(key.clone());
        }
        resolved.insert((relation_schema.clone(), name.clone()), available.clone());
        if conflicts.len() != start {
            skipped_objects.record(&key, &conflicts[start..]);
            if let Some(override_value) = table_override {
                database_conflicts.insert(key.clone(), override_value);
            }
        }
        if is_view || conflicts.len() != start {
            if let Some(override_value) = view_override {
                database_views.insert(key.clone(), override_value);
            }
        }
        if !omitted_partition_leaf {
            coverage.record_in_scope(
                &key,
                relation,
                observed,
                &available,
                skipped_objects.contains_table(&key),
            );
        }
    }
    let object_overlay = super::objects::reconcile(
        state,
        scope.as_deref(),
        &mut sql,
        &mut source,
        &mut conflicts,
        &mut skipped_objects,
        false,
    );
    database_conflicts.extend(super::drops::reconcile(
        state,
        &sql,
        &mut source,
        &mut conflicts,
    ));
    finalize::absorb_catalog_only(
        &mut sql,
        source,
        scope.as_deref(),
        schema,
        &mut coverage,
        &mut database_index_tables,
    );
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
        database_complete_categories: BTreeSet::new(),
        database_index_tables,
        observed_index_tables,
        complete_database_projection_index_state: false,
    };
    finalize::finish_database_projection(
        &mut result,
        state,
        database_conflicts,
        database_views,
        object_overlay,
        &observed_coverage,
        &observed_index_tables,
        scope.as_deref(),
    );
    let sql_schema = result.sql.schema.clone();
    super::coverage_state::SupplementCoverage::finish_opaque(
        state,
        &mut result,
        sql_schema.as_deref(),
    );
    result.sql.coverage = super::coverage::level(&result.complete_categories);
    result.database_conflicts.coverage =
        super::coverage::level(&result.database_complete_categories);
    Ok(result)
}
