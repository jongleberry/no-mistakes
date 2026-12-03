use crate::schema_state::SchemaState;
use std::collections::{btree_map::Entry, BTreeMap, VecDeque};

type RelationKey = (String, String);

pub(in crate::schema_state::replay) fn inheritance_order<'a>(
    state: &'a SchemaState,
    root: &'a RelationKey,
) -> Vec<RelationKey> {
    let children = inheritance_children(state);
    let mut incoming = BTreeMap::from([(root, 0)]);
    let mut pending = VecDeque::from([root]);
    while let Some(parent) = pending.pop_front() {
        for &child in children.get(parent).into_iter().flatten() {
            match incoming.entry(child) {
                Entry::Occupied(mut count) => *count.get_mut() += 1,
                Entry::Vacant(entry) => {
                    entry.insert(1);
                    pending.push_back(child);
                }
            }
        }
    }

    if incoming[root] != 0 {
        return Vec::new();
    }
    let mut ordered = Vec::with_capacity(incoming.len());
    let mut ready = VecDeque::from([root]);
    while let Some(parent) = ready.pop_front() {
        ordered.push(parent.clone());
        for &child in children.get(parent).into_iter().flatten() {
            let remaining = incoming.get_mut(child).expect("reachable child");
            *remaining -= 1;
            if *remaining == 0 {
                ready.push_back(child);
            }
        }
    }
    ordered
}

fn inheritance_children(state: &SchemaState) -> BTreeMap<&RelationKey, Vec<&RelationKey>> {
    let mut children = BTreeMap::new();
    for (key, relation) in &state.relations {
        for parent in relation.partition_of.iter().chain(&relation.inherited_from) {
            children.entry(parent).or_insert_with(Vec::new).push(key);
        }
    }
    children
}
