use super::super::coverage::{output_key, ObservedCoverage};
use super::super::objects::ObjectOverlay;
use super::super::CatalogSupplement;
use crate::catalog::snapshot::{Snapshot, SnapshotTable, SnapshotView};
use no_mistakes_postgres_sql::SchemaState;
use std::collections::{BTreeMap, BTreeSet};

pub(super) fn absorb_catalog_only(
    sql: &mut Snapshot,
    mut source: Snapshot,
    observed_schema: Option<&str>,
    replay_schema: Option<&str>,
    coverage: &mut super::super::coverage_state::SupplementCoverage,
    database_index_tables: &mut BTreeSet<String>,
) {
    for (key, table) in &source.tables {
        database_index_tables.insert(output_key(key, observed_schema, replay_schema));
        coverage.record_catalog_only(table);
    }
    sql.tables.extend(
        source
            .tables
            .into_iter()
            .map(|(key, table)| (output_key(&key, observed_schema, replay_schema), table)),
    );
    super::super::objects::extend_catalog_only(
        sql,
        std::mem::take(&mut source.functions),
        std::mem::take(&mut source.enums),
        std::mem::take(&mut source.views),
        observed_schema,
        replay_schema,
    );
    sql.search_path_evidence = source.search_path_evidence;
    sql.current_database = source.current_database;
}

pub(super) fn apply_database_conflicts(
    snapshot: &mut Snapshot,
    tables: BTreeMap<String, Option<SnapshotTable>>,
    views: BTreeMap<String, Option<SnapshotView>>,
) {
    super::super::objects::apply_table_overlay(snapshot, tables);
    for (key, view) in views {
        if let Some(view) = view {
            snapshot.views.insert(key, view);
        } else {
            snapshot.views.remove(&key);
        }
    }
}

pub(super) struct DatabaseOverlay {
    pub(super) tables: BTreeMap<String, Option<SnapshotTable>>,
    pub(super) views: BTreeMap<String, Option<SnapshotView>>,
    pub(super) objects: ObjectOverlay,
}

/// Index the merged projection's function keys by canonical identity (types
/// only), so exact routine lookups match catalog keys spelled with declared
/// argument names.
pub(super) fn index_canonical_functions(result: &mut CatalogSupplement, state: &SchemaState) {
    result.canonical_functions = super::super::objects::canonical_identity_index(
        &result.sql.functions,
        result.sql.schema.as_deref(),
        state,
    );
}

pub(super) fn finish_database_projection(
    result: &mut CatalogSupplement,
    state: &SchemaState,
    overlay: DatabaseOverlay,
    observed: &ObservedCoverage,
    scope: Option<&str>,
) {
    refresh_leaf_keys(state, &mut result.database_conflicts, &overlay.tables);
    apply_database_conflicts(
        &mut result.database_conflicts,
        overlay.tables,
        overlay.views,
    );
    overlay.objects.apply(&mut result.database_conflicts);
    apply_database_column_types(&mut result.database_conflicts);
    result.database_complete_categories =
        super::super::coverage::database(state, &result.database_conflicts, observed, scope);
    result.complete_database_projection_index_state = result
        .database_conflicts
        .tables
        .keys()
        .all(|key| result.observed_index_tables.contains(key));
}

fn apply_database_column_types(snapshot: &mut Snapshot) {
    for column in snapshot
        .tables
        .values_mut()
        .filter_map(|table| table.columns.as_mut())
        .flat_map(BTreeMap::values_mut)
    {
        if let Some(observed) = column.database_type.take() {
            column.data_type = observed.data_type;
            column.comment = observed.comment;
            column.type_uncertainty = None;
        }
    }
}

// A parent replacement changes the keys enforced on otherwise matching leaves.
// Replaced leaves get the observed local definitions from the overlay itself.
fn refresh_leaf_keys(
    state: &SchemaState,
    snapshot: &mut Snapshot,
    replacements: &BTreeMap<String, Option<SnapshotTable>>,
) {
    use crate::catalog::from_state::format_relation_key;
    use no_mistakes_postgres_sql::idents::pg_quote_ident;

    let schema = snapshot.schema.as_deref();
    for ((owner, name), relation) in &state.relations {
        if schema.is_some_and(|schema| schema != owner)
            || !relation.coverage.non_primary_constraints_proven()
        {
            continue;
        }
        let name = format_relation_key(owner, name, schema);
        let Some(leaf) = snapshot.tables.get_mut(&name) else {
            continue;
        };
        let Some(parent) = leaf
            .partition_of
            .as_ref()
            .and_then(|key| replacements.get(key))
        else {
            continue;
        };
        for key in relation.foreign_keys.values() {
            let Some((_, _, parent_key)) = &key.partition_of else {
                continue;
            };
            let child_key = pg_quote_ident(&key.name);
            let selected = parent
                .as_ref()
                .and_then(|table| table.foreign_keys.get(&pg_quote_ident(parent_key)));
            if let Some(selected) = selected {
                leaf.foreign_keys.insert(child_key, selected.clone());
            } else {
                leaf.foreign_keys.remove(&child_key);
            }
        }
    }
}
