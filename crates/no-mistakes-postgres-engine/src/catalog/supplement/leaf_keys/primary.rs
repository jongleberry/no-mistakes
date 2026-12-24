use crate::catalog::from_state::format_relation_key;
use crate::catalog::SchemaCatalog;
use no_mistakes_postgres_sql::{
    SchemaCoverageCategory::Columns, SchemaRelation, SchemaRelationKind, SchemaState,
};
use std::collections::BTreeSet;

// A partition cannot have a primary key of its own when an ancestor has one, so
// the key of an ordinary leaf is a copy as soon as a visible ancestor has it.
pub(in super::super) fn record_covered_primary(state: &SchemaState, catalog: &mut SchemaCatalog) {
    for ((owner, name), relation) in &state.relations {
        let schema = catalog.declared_schema();
        if schema.is_some_and(|schema| owner != schema)
            || relation.kind == SchemaRelationKind::PartitionedTable
        {
            continue;
        }
        let covered = covered_columns(state, catalog, relation);
        if !covered.is_empty() {
            let table = format_relation_key(owner, name, schema);
            catalog
                .locations
                .shape
                .covered_primary_columns
                .insert(table, covered);
        }
    }
}

impl SchemaCatalog {
    /// Primary key columns of a partition that are checked on a visible ancestor.
    pub fn covered_primary_columns(&self, table: &str) -> Option<&BTreeSet<String>> {
        self.locations.shape.covered_primary_columns.get(table)
    }
}

fn covered_columns(
    state: &SchemaState,
    catalog: &SchemaCatalog,
    leaf: &SchemaRelation,
) -> BTreeSet<String> {
    let mut covered = BTreeSet::new();
    let Some(primary) = &leaf.primary_key else {
        return covered;
    };
    let mut seen = BTreeSet::new();
    let mut relation = leaf;
    while let Some(link @ (owner, table)) = &relation.partition_of {
        if !seen.insert(link) {
            break;
        }
        let source = crate::catalog::from_state::format_scoped_reference(
            owner,
            table,
            catalog.declared_schema(),
        );
        covered.extend(checked_columns(catalog, &source, &primary.columns));
        let Some(parent) = state.relation(owner, table) else {
            break;
        };
        relation = parent;
    }
    covered
}

// The columns that a key-type check can judge on `source` itself.
fn checked_columns(catalog: &SchemaCatalog, source: &str, key: &[String]) -> Vec<String> {
    catalog
        .table(source)
        .filter(|table| {
            catalog.shape_category_known(&table.name, Columns)
                && catalog.shape_non_primary_constraints_known(&table.name)
                && table.primary_key.as_deref() == Some(key)
                && table.indexes.iter().any(|index| index.primary)
        })
        .into_iter()
        .flat_map(|table| {
            table.columns.iter().filter(|column| {
                key.contains(&column.name)
                    && catalog.shape_column_type_known(&table.name, &column.name)
            })
        })
        .map(|column| column.name.clone())
        .collect()
}
