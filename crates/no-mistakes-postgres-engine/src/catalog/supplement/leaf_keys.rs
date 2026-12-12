use crate::catalog::from_state::format_relation_key;
use crate::catalog::snapshot::{Snapshot, SnapshotTable};
use crate::catalog::{RelationKind, SchemaCatalog};
use no_mistakes_postgres_sql::{idents::pg_quote_ident, SchemaRelation, SchemaState};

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
pub(super) fn deduplicate_shape(state: &SchemaState, snapshot: &mut Snapshot) {
    let schema = snapshot.schema.as_deref();
    for ((owner, name), relation) in &state.relations {
        if schema.is_some_and(|schema| owner != schema)
            || !relation.coverage.non_primary_constraints_proven()
        {
            continue;
        }
        let table = format_relation_key(owner, name, schema);
        for key in relation.foreign_keys.values() {
            if super::constraints::inherited_leaf_key(relation, key)
                && visible_source(state, snapshot, key)
            {
                if let Some(leaf) = snapshot.tables.get_mut(&table) {
                    leaf.foreign_keys.remove(&pg_quote_ident(&key.name));
                }
            }
        }
    }
}

fn visible_source<'a>(
    state: &'a SchemaState,
    snapshot: &Snapshot,
    mut key: &'a no_mistakes_postgres_sql::SchemaForeignKey,
) -> bool {
    let mut seen = std::collections::BTreeSet::new();
    while let Some(link @ (owner, table, name)) = &key.partition_of {
        if !seen.insert(link) {
            return false;
        }
        let source = crate::catalog::from_state::format_scoped_reference(
            owner,
            table,
            snapshot.schema.as_deref(),
        );
        if snapshot
            .tables
            .get(&source)
            .is_some_and(|parent| parent.foreign_keys.contains_key(&pg_quote_ident(name)))
        {
            return true;
        }
        let Some(parent) = state
            .relation(owner, table)
            .and_then(|parent| parent.foreign_keys.get(name))
        else {
            return false;
        };
        key = parent;
    }
    false
}
