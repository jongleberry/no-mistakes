use super::{take_index_constraint, RelationKey, SchemaState};
use std::collections::BTreeSet;

pub(in crate::schema_state::replay::alter) fn drop_inherited_check(
    state: &mut SchemaState,
    root: &RelationKey,
    name: &str,
    only: bool,
) {
    let mut dropped = BTreeSet::from([root.clone()]);
    for key in super::super::resolve::inheritance_order(state, root)
        .into_iter()
        .skip(1)
    {
        let relation = state
            .relations
            .get_mut(&key)
            .expect("existing mutation target");
        let parents = relation
            .inherited_from
            .iter()
            .chain(relation.partition_of.iter());
        let count = parents.filter(|parent| dropped.contains(*parent)).count();
        if count == 0 {
            continue;
        }
        if let Some(check) = relation.check_constraints.get_mut(name) {
            check.inheritance_count = check.inheritance_count.saturating_sub(count);
            check.local |= only;
            if check.inheritance_count == 0 && !check.local {
                relation.check_constraints.remove(name);
                dropped.insert(key);
            }
        }
    }
}

pub(in crate::schema_state::replay) fn drop_partition_indexes(
    state: &mut SchemaState,
    root: &RelationKey,
    name: &str,
) -> Vec<(RelationKey, Vec<String>)> {
    let mut dropped = BTreeSet::from([(root.0.clone(), root.1.clone(), name.to_string())]);
    let mut keys = Vec::new();
    for key in super::super::super::resolve::descendant_closure(state, root.clone(), false)
        .into_iter()
        .skip(1)
    {
        let relation = state
            .relations
            .get_mut(&key)
            .expect("existing mutation target");
        let indexes: Vec<_> = relation
            .indexes
            .iter()
            .filter(|(_, idx)| {
                idx.partition_of
                    .as_ref()
                    .is_some_and(|parent| dropped.contains(parent))
            })
            .map(|(name, _)| name.clone())
            .collect();
        let mut synced = false;
        for name in indexes {
            let index = relation
                .indexes
                .remove(&name)
                .expect("selected attached index");
            synced = true;
            take_index_constraint(relation, &name);
            if let Some(columns) = super::super::columns::referenced_key_columns(&index) {
                keys.push((key.clone(), columns));
            }
            dropped.insert((key.0.clone(), key.1.clone(), name));
        }
        if synced {
            state.sync_relation_namespace(&key);
        }
    }
    keys
}

pub(in crate::schema_state::replay::alter) fn drop_partition_foreign_keys(
    state: &mut SchemaState,
    root: &RelationKey,
    name: &str,
) {
    let mut dropped = BTreeSet::from([(root.0.clone(), root.1.clone(), name.to_string())]);
    for key in super::super::super::resolve::descendant_closure(state, root.clone(), false)
        .into_iter()
        .skip(1)
    {
        let relation = state
            .relations
            .get_mut(&key)
            .expect("existing mutation target");
        relation.foreign_keys.retain(|name, fk| {
            if fk
                .partition_of
                .as_ref()
                .is_some_and(|parent| dropped.contains(parent))
            {
                dropped.insert((key.0.clone(), key.1.clone(), name.clone()));
                false
            } else {
                true
            }
        });
    }
}
