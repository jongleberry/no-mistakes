use crate::catalog::from_state::format_relation_key;
use crate::catalog::snapshot::{Snapshot, SnapshotTable};
use crate::catalog::{RelationKind, SchemaCatalog};
use no_mistakes_postgres_sql::{idents::pg_quote_ident, SchemaRelation, SchemaState};
use std::collections::BTreeSet;

mod primary;
pub(super) use primary::record_covered_primary;

pub(super) fn has_local_key(relation: &SchemaRelation) -> bool {
    relation
        .foreign_keys
        .values()
        .any(|key| key.partition_of.is_none())
}

fn retain_local(relation: &SchemaRelation, table: &mut SnapshotTable) {
    if relation.coverage.non_primary_constraints_proven() {
        for key in relation.foreign_keys.values() {
            if super::constraints::inherited_leaf_key(relation, key) {
                table.foreign_keys.remove(&pg_quote_ident(&key.name));
            }
        }
    }
}

// Discard replayed clones before applying observed local keys, which may reuse
// a clone's name. Keep replay evidence for parents outside the catalog scope.
pub(super) fn remove_clones(state: &SchemaState, snapshot: &mut Snapshot) {
    let schema = snapshot.schema.as_deref();
    for ((owner, name), relation) in &state.relations {
        if schema.is_some_and(|schema| schema != owner) || relation.foreign_keys.is_empty() {
            continue;
        }
        let name = format_relation_key(owner, name, schema);
        let parent = snapshot
            .tables
            .get(&name)
            .and_then(|leaf| leaf.partition_of.as_ref());
        if parent.is_some_and(|parent| snapshot.tables.contains_key(parent)) {
            let leaf = snapshot.tables.get_mut(&name).expect("selected leaf");
            retain_local(relation, leaf);
        }
    }
}

// Generated catalogs list effective constraints on partitioned nodes and
// local constraints on ordinary leaves. Select both ends after reconciliation.
// Keep the parent's identity even if a local key shares its name.
pub(super) fn inherit(catalog: &mut SchemaCatalog) {
    let inherited: Vec<_> = catalog
        .model_tables
        .iter()
        .filter_map(|(name, leaf)| {
            if leaf.relation_kind != RelationKind::Table {
                return None;
            }
            let parent = catalog.table(leaf.partition_of.as_deref()?)?;
            (parent.relation_kind == RelationKind::PartitionedTable)
                .then(|| (name.clone(), parent.foreign_keys.clone()))
        })
        .collect();
    for (name, keys) in inherited {
        let leaf = catalog.model_tables.get_mut(&name).expect("selected leaf");
        for key in keys {
            if !leaf.foreign_keys.contains(&key) {
                leaf.foreign_keys.push(key);
            }
        }
    }
}

// An out-of-scope partition can both introduce a key and relay other keys
// from in-scope ancestors. Only suppress copies with visible source evidence.
pub(super) fn deduplicate_shape(state: &SchemaState, catalog: &mut SchemaCatalog) {
    for ((owner, name), relation) in &state.relations {
        let schema = catalog.declared_schema();
        if schema.is_some_and(|schema| owner != schema)
            || !relation.coverage.non_primary_constraints_proven()
            || relation.foreign_keys.is_empty()
        {
            continue;
        }
        let table = format_relation_key(owner, name, schema);
        for key in relation
            .foreign_keys
            .values()
            .filter(|key| super::constraints::inherited_leaf_key(relation, key))
        {
            let covered = covered_columns(state, catalog, key);
            if covered.is_empty() {
                continue;
            }
            let name = pg_quote_ident(&key.name);
            if covered.len() == key.columns.len() {
                let normalized = crate::catalog::names::normalize_table_name(&table);
                if let Some(leaf) = catalog.model_tables.get_mut(&normalized) {
                    leaf.foreign_keys.retain(|key| key.name != name);
                }
            } else {
                // Keep the full key for evidence warnings and allowance auditing.
                catalog
                    .locations
                    .shape
                    .covered_key_columns
                    .entry(table.clone())
                    .or_default()
                    .insert(name, covered);
            }
        }
    }
}

impl SchemaCatalog {
    /// Columns already checked on a visible ancestor of a partially covered foreign key.
    pub fn covered_key_columns(&self, table: &str, key: &str) -> Option<&BTreeSet<String>> {
        self.locations
            .shape
            .covered_key_columns
            .get(table)?
            .get(key)
    }
}

fn covered_columns<'a>(
    state: &'a SchemaState,
    catalog: &SchemaCatalog,
    mut key: &'a no_mistakes_postgres_sql::SchemaForeignKey,
) -> BTreeSet<String> {
    let mut covered = BTreeSet::new();
    let mut seen = BTreeSet::new();
    while let Some(link @ (owner, table, name)) = &key.partition_of {
        if !seen.insert(link) {
            break;
        }
        let source = crate::catalog::from_state::format_scoped_reference(
            owner,
            table,
            catalog.declared_schema(),
        );
        record_covered(catalog, &source, name, &key.columns, &mut covered);
        if covered.len() == key.columns.len() {
            break;
        }
        let Some(parent) = state
            .relation(owner, table)
            .and_then(|parent| parent.foreign_keys.get(name))
        else {
            break;
        };
        key = parent;
    }
    covered
}

// An ancestor with a constraint but no usable type evidence cannot replace
// the leaf in a key-type check. Evaluate this after resolving supplements.
fn record_covered(
    catalog: &SchemaCatalog,
    source: &str,
    name: &str,
    columns: &[String],
    covered: &mut BTreeSet<String>,
) {
    use no_mistakes_postgres_sql::SchemaCoverageCategory::Columns;
    let Some(table) = catalog.table(source) else {
        return;
    };
    let name = pg_quote_ident(name);
    if catalog.shape_category_known(&table.name, Columns)
        && catalog.shape_non_primary_constraints_known(&table.name)
        && table
            .foreign_keys
            .iter()
            .any(|key| key.name == name && key.columns == columns)
    {
        covered.extend(
            columns
                .iter()
                .filter(|column| {
                    catalog.shape_column_type_known(&table.name, column)
                        && table
                            .columns
                            .iter()
                            .any(|candidate| candidate.name == **column)
                })
                .cloned(),
        );
    }
}
