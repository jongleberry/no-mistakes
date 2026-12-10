use super::CatalogSupplement;
use crate::catalog::{from_state::format_relation_key, snapshot::Snapshot};
use anyhow::Result;
use no_mistakes_postgres_sql::{SchemaCoverageCategory, SchemaRelationKind, SchemaState};
use std::collections::{btree_map::Entry, BTreeMap, BTreeSet};

mod finalize;
mod objects;
mod prepare;
mod qualify;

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
    let pg_catalog_relations = prepared.pg_catalog_relations;
    let mut sql = super::static_snapshot(state, schema);
    let mut conflicts = Vec::new();
    let mut skipped_objects = super::skip::SkippedObjects::default();
    let mut database_conflicts = BTreeMap::new();
    let mut database_views = BTreeMap::new();
    let mut resolved = BTreeMap::new();
    let mut confirmed_absent_tables = BTreeSet::new();
    let mut database_index_tables = BTreeSet::new();
    let mut coverage = super::coverage_state::SupplementCoverage::new(&source, schema);
    let observed_coverage = super::coverage::ObservedCoverage::from_snapshot(&source);
    let mut object_conflicts = Vec::new();
    let objects = super::objects::reconcile(
        state,
        scope.as_deref(),
        &mut sql,
        &mut source,
        &mut object_conflicts,
        &mut skipped_objects,
        pg_catalog_relations.as_ref(),
    );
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
        if matches!(
            relation.kind,
            SchemaRelationKind::View | SchemaRelationKind::MaterializedView
        ) {
            if let Some(view) = objects.views.get(&(relation_schema.clone(), name.clone())) {
                resolved.insert(
                    (relation_schema.clone(), name.clone()),
                    view.available.clone(),
                );
                if view.observed {
                    coverage.record_in_scope(
                        &key,
                        relation,
                        view.observed,
                        &view.available,
                        skipped_objects.contains_relation(&key),
                    );
                } else {
                    coverage.record_uncatalogued(&key);
                }
            }
            continue;
        }
        let observed_key = format_relation_key(relation_schema, name, scope.as_deref());
        let start = conflicts.len();
        let Entry::Occupied(entry) = sql.tables.entry(key.clone()) else {
            continue;
        };
        let candidate = source.tables.remove(&observed_key);
        let view = source.views.remove(&observed_key);
        let observed = candidate.is_some() || view.is_some();
        let omitted_leaves = |parent: &(String, String)| {
            prepare::omitted_leaves(&parent_omitted_leaves, scope.as_deref(), parent)
        };
        if !observed && super::table::catalog_can_confirm_absence(relation, omitted_leaves) {
            entry.remove();
            let relation_key = (relation_schema.clone(), name.clone());
            confirmed_absent_tables.insert(relation_key.clone());
            resolved.insert(relation_key, BTreeSet::from(SchemaCoverageCategory::ALL));
            continue;
        }
        let parent_omits = (!relation.may_be_absent())
            .then(|| relation.partition_of.as_ref().and_then(omitted_leaves))
            .flatten();
        let baseline = entry.into_mut();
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
        if observed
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
            database_conflicts.insert(key.clone(), candidate.clone());
            if let Some(view) = view.clone() {
                database_views.insert(key.clone(), Some(view));
            }
        }
        if !omitted_partition_leaf {
            coverage.record_in_scope(
                &key,
                relation,
                observed,
                &available,
                skipped_objects.contains_relation(&key),
            );
        }
    }
    conflicts.extend(object_conflicts);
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
    locations.record_schema_locations(state, schema, false);
    objects::fill_relation_coverage(&mut locations, &resolved, schema);
    let mut result = CatalogSupplement {
        conflicts,
        reference,
        database_conflicts: sql.clone(),
        sql,
        skipped_objects,
        resolved,
        confirmed_absent_tables,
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
        finalize::DatabaseOverlay {
            tables: database_conflicts,
            views: database_views,
            objects: objects.overlay,
        },
        &observed_coverage,
        scope.as_deref(),
    );
    super::coverage_state::SupplementCoverage::finish_opaque(state, &mut result, schema);
    result
        .sql
        .set_projected_coverage(super::coverage::level(&result.complete_categories));
    result
        .database_conflicts
        .set_projected_coverage(super::coverage::level(&result.database_complete_categories));
    Ok(result)
}
