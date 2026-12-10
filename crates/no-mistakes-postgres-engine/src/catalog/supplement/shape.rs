use super::{build, coverage, CatalogSupplement, SchemaCatalog};
mod auxiliary;
mod column_types;
mod reads;
use crate::catalog::from_state::{convert_index, format_relation_key, snapshot_from_state};
use crate::catalog::migration_shape::UnknownColumnTypes;
use crate::catalog::names::split_key;
use crate::catalog::snapshot::SnapshotTable;
use anyhow::Result;
use no_mistakes_postgres_sql::{
    SchemaCoverageCategory as Category, SchemaProvenance, SchemaRelationKind, SchemaState,
};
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
    let schema = supplement.map_or(schema, |input| input.sql.schema.as_deref());
    let mut shape = snapshot_from_state(state, schema);
    let empty = BTreeMap::new();
    let resolved = supplement.map_or(&empty, |input| &input.resolved);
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
                name,
                supplement,
            ));
            continue;
        };
        if let Some(observed) = observed {
            for category in resolved.get(key).into_iter().flatten().copied() {
                if !relation.coverage.category(category).is_proven() {
                    fill(table, observed, category);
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

    let mut supplemental_tables = BTreeMap::new();
    if let Some(input) = supplement {
        for (name, table) in &input.sql.tables {
            let (owner, bare) = split_key(name);
            let key = (
                owner
                    .or_else(|| schema.map(str::to_owned))
                    .unwrap_or_else(|| "public".into()),
                bare,
            );
            if state.relations.contains_key(&key) || state.dropped_tables.contains_key(&key) {
                continue;
            }
            let unknown = state.opaque_statements.iter().find(|statement| {
                statement
                    .target
                    .as_ref()
                    .is_none_or(|target| *target == key)
                    && statement.categories.len() == Category::ALL.len()
            });
            if let Some(statement) = unknown {
                shape.tables.insert(name.clone(), table.clone());
                supplemental_tables.insert(
                    name.clone(),
                    (
                        SchemaProvenance::new(&statement.file, statement.line),
                        table.columns.is_some(),
                    ),
                );
            }
        }
    }

    let mut unknown_types = UnknownColumnTypes::new();
    let mut supplemental_enums = supplemental_enums;
    column_types::project(
        &mut shape,
        state,
        supplement,
        &mut unknown_types,
        &mut supplemental_enums,
    );
    let mut incomplete = Category::ALL
        .into_iter()
        .filter(|category| {
            state.opaque_statements.iter().any(|statement| {
                coverage::opaque_in_scope(statement, schema)
                    && statement.categories.contains(category)
                    && !(statement.query_catalog_only
                        && statement
                            .target
                            .as_ref()
                            .is_some_and(|key| supplemental_views.contains_key(key)))
                    && !supplement.is_some_and(|input| input.resolves_statement(statement))
            }) || state.relations.iter().any(|(key, relation)| {
                !relation.temporary
                    && matches!(
                        relation.kind,
                        SchemaRelationKind::Table | SchemaRelationKind::PartitionedTable
                    )
                    && schema.is_none_or(|scope| scope == key.0)
                    && !relation.coverage.category(*category).is_proven()
                    && !resolved.get(key).is_some_and(|set| set.contains(category))
            })
        })
        .collect::<BTreeSet<_>>();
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
            &supplemental_tables,
            &supplemental_enums,
            supplemental_views.into_values(),
        )
        .with_unknown_column_types(unknown_types);
    catalog.locations.shape.unobserved_view_moves =
        supplement.is_none() && state.has_possible_view_moves(schema);
    catalog.uncertain_view_presence = uncertain_view_presence;
    catalog.locations.shape.system_inventory_gaps = system_inventory_gaps;
    catalog.cache_recovered_view_queries(recovered_queries);
    Ok(catalog)
}

fn fill(target: &mut SnapshotTable, observed: &SnapshotTable, category: Category) {
    match category {
        Category::Columns => target.columns.clone_from(&observed.columns),
        Category::Constraints => {
            target.primary_key.clone_from(&observed.primary_key);
            target.foreign_keys.clone_from(&observed.foreign_keys);
            target
                .check_constraints
                .clone_from(&observed.check_constraints);
            target
                .unique_constraints
                .clone_from(&observed.unique_constraints);
        }
        Category::Indexes => target.indexes.clone_from(&observed.indexes),
        Category::Triggers => target.triggers.clone_from(&observed.triggers),
        Category::Partitions => {
            target.partition_of.clone_from(&observed.partition_of);
            target.inherited_from.clone_from(&observed.inherited_from);
            target.has_descendants = observed.has_descendants;
            target.omitted_partition_leaves = observed.omitted_partition_leaves;
            target
                .physical_partition
                .clone_from(&observed.physical_partition);
        }
        Category::Rls => {}
    }
}
