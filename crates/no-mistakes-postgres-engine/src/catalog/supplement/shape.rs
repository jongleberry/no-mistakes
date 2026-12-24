use super::shape_saved::OrderingEvidence;
use super::{build, coverage, CatalogSupplement, SchemaCatalog};
pub(crate) mod auxiliary;
mod column_types;
mod evidence;
mod ordering;
mod reads;
mod table_categories;
use crate::catalog::from_state::{convert_index, format_relation_key, snapshot_from_state};
use crate::catalog::migration_shape::UnknownColumnTypes;

use crate::catalog::snapshot::SnapshotTable;
use anyhow::Result;
use no_mistakes_postgres_sql::{SchemaCoverageCategory as Category, SchemaProvenance, SchemaState};
use std::collections::{BTreeMap, BTreeSet};

#[cfg(test)]
mod tests;

/// Reuse the rule-facing schema adapter, including authored index and routine
/// definitions, with observed fields used only where replay lost evidence.
pub fn migration_shape_projection(
    state: &SchemaState,
    schema: Option<&str>,
    supplement: Option<&CatalogSupplement>,
) -> Result<SchemaCatalog> {
    project(state, schema, supplement, None)
}

pub(crate) fn migration_ordering_shape_projection(
    state: &SchemaState,
    schema: Option<&str>,
    ordering: &OrderingEvidence,
) -> Result<SchemaCatalog> {
    project(state, schema, None, Some(ordering))
}

fn project(
    state: &SchemaState,
    schema: Option<&str>,
    supplement: Option<&CatalogSupplement>,
    ordering: Option<&OrderingEvidence>,
) -> Result<SchemaCatalog> {
    let schema = supplement.map_or(schema, |input| input.sql.schema.as_deref());
    let mut shape = snapshot_from_state(state, schema);
    // Ordering resolution extends the resolved set as staleness guards accept
    // rows, so the projection owns a mutable copy either way.
    let mut resolved_owned = supplement.map_or_else(BTreeMap::new, |input| input.resolved.clone());
    let resolved = &mut resolved_owned;
    let inputs = ordering::inputs::inputs(ordering, schema);
    let mut ordering_columns: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut uncertain_view_presence = BTreeSet::new();
    let mut recovered_queries = BTreeMap::new();
    let mut system_inventory_gaps = BTreeSet::new();
    let without_system_inventory = supplement.filter(|input| {
        input
            .sql
            .search_path_evidence
            .get("pg_catalog")
            .is_none_or(Option::is_none)
    });
    for (key, relation) in &state.relations {
        let name = format_relation_key(&key.0, &key.1, schema);
        if schema.is_some_and(|scope| scope != key.0) || relation.temporary {
            continue;
        }
        let ordering_observed = inputs
            .tables
            .get(&key.1)
            .copied()
            .filter(|_| inputs.schema.is_some_and(|scope| scope == key.0));
        if let Some(observed) = ordering_observed {
            ordering::resolve_ordering(key, relation, observed, schema, inputs.schema, resolved);
        }
        let observed = supplement.and_then(|input| input.sql.tables.get(&name));
        if supplement.is_some_and(|input| input.confirmed_absent_tables.contains(key)) {
            shape.tables.remove(&name);
            continue;
        }
        let Some(table) = shape.tables.get_mut(&name) else {
            if without_system_inventory.is_some_and(|input| input.sql.views.contains_key(&name))
                && auxiliary::uses_system_relation(relation)
            {
                system_inventory_gaps.insert(name.clone());
            }
            uncertain_view_presence.extend(auxiliary::restore_view(
                &mut shape.views,
                &mut recovered_queries,
                relation,
                name.clone(),
                supplement,
            ));
            // Apply the reconciled value after presence recovery, including
            // an observed absence of documentation on a surviving view.
            if !relation.coverage.table_comments.is_proven()
                && resolved
                    .get(key)
                    .is_some_and(|set| set.contains(&Category::TableComments))
            {
                if let Some((view, observed)) = shape
                    .views
                    .get_mut(&name)
                    .zip(supplement.and_then(|input| input.sql.views.get(&name)))
                {
                    view.comment.clone_from(&observed.comment);
                }
            }
            continue;
        };
        if let Some(observed) = ordering_observed {
            if let Some(sourced) = ordering::fill_ordering(table, relation, observed, schema) {
                ordering_columns.insert(name.clone(), sourced);
            }
        }
        if let Some(observed) = observed {
            for category in resolved.get(key).into_iter().flatten().copied() {
                if !relation.coverage.category(category).is_proven() {
                    table_categories::fill(table, observed, category);
                }
            }
            if let Some((known, supplied)) = table
                .physical_partition
                .as_mut()
                .zip(observed.physical_partition.as_ref())
            {
                known.default_leaf_only = known
                    .default_leaf_only()
                    .or_else(|| supplied.default_leaf_only());
                known.default_only = known.default_only.or(supplied.default_only);
            }
        }
        if !relation.coverage.columns.is_proven() || !relation.coverage.indexes.is_proven() {
            for index in relation.indexes.values().filter(|index| index.proven) {
                let name = no_mistakes_postgres_sql::idents::pg_quote_ident(&index.name);
                table
                    .indexes
                    .entry(name)
                    .or_insert_with(|| convert_index(index));
            }
        }
    }
    let supplemental_views = auxiliary::restore_moved_views(&mut shape, state, supplement);
    let supplemental_enums = auxiliary::fill_referenced_enums(&mut shape, state, supplement);

    let supplemental_tables =
        evidence::collect_supplemental_tables(&mut shape, state, supplement, schema);

    let mut unknown_types = UnknownColumnTypes::new();
    let mut supplemental_enums = supplemental_enums;
    column_types::project(
        &mut shape,
        state,
        supplement,
        &mut unknown_types,
        &mut supplemental_enums,
    );
    let mut incomplete = evidence::incomplete_categories(
        state,
        schema,
        supplement,
        ordering,
        resolved,
        &supplemental_views,
    );
    if supplemental_tables
        .values()
        .any(|(_, columns_known)| !columns_known)
    {
        incomplete.insert(Category::Columns);
    }
    if !incomplete.is_empty() {
        shape.set_projected_coverage(super::CatalogCoverage::Partial);
    }
    let mut catalog = build::from_snapshot("<migration-schema>", shape)?
        .with_migration_locations(
            state,
            resolved,
            incomplete,
            super::super::migration_shape::Supplemental {
                tables: &supplemental_tables,
                enums: &supplemental_enums,
                views: supplemental_views.into_values(),
            },
            super::super::migration_shape::OrderingOverlay {
                columns: &ordering_columns,
                tables: inputs.present.as_ref(),
            },
        )
        .with_unknown_column_types(unknown_types);
    super::leaf_keys::deduplicate_shape(state, &mut catalog);
    super::leaf_keys::record_covered_primary(state, &mut catalog);
    catalog.locations.shape.unobserved_view_moves =
        supplement.is_none() && state.has_possible_view_moves(schema);
    catalog.uncertain_view_presence = uncertain_view_presence;
    catalog.locations.shape.system_inventory_gaps = system_inventory_gaps;
    catalog.cache_recovered_view_queries(recovered_queries);
    Ok(catalog)
}
