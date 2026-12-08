use crate::schema_state::SchemaState;
use std::collections::{btree_map::Entry, BTreeMap, BTreeSet, VecDeque};

type RelationKey = (String, String);

pub(in crate::schema_state::replay) fn inheritance_order<'a>(
    state: &'a SchemaState,
    root: &'a RelationKey,
) -> Vec<RelationKey> {
    let children = children_by_parent(state, true);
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

pub(super) fn children_by_parent(
    state: &SchemaState,
    include_inheritance: bool,
) -> BTreeMap<&RelationKey, Vec<&RelationKey>> {
    let mut children = BTreeMap::new();
    for (key, relation) in &state.relations {
        if let Some(parent) = &relation.partition_of {
            children.entry(parent).or_insert_with(Vec::new).push(key);
        }
        if include_inheritance {
            for parent in &relation.inherited_from {
                children.entry(parent).or_insert_with(Vec::new).push(key);
            }
        }
    }
    children
}

pub(in crate::schema_state::replay) struct Descendants {
    pub(in crate::schema_state::replay) dropped: Vec<RelationKey>,
    pub(in crate::schema_state::replay) uncertain: Vec<RelationKey>,
}

pub(in crate::schema_state::replay) fn drop_descendant_closure(
    state: &SchemaState,
    root: RelationKey,
    include_inheritance: bool,
) -> Descendants {
    let children = children_by_parent(state, include_inheritance);
    let mut visited = BTreeSet::from([&root]);
    let mut queue = VecDeque::from([(&root, true)]);
    let mut dropped = vec![root.clone()];
    let mut uncertain = Vec::<RelationKey>::new();
    while let Some((parent, parent_dropped)) = queue.pop_front() {
        for &child in children.get(parent).into_iter().flatten() {
            if !visited.insert(child) {
                continue;
            }
            let child_dropped =
                parent_dropped && state.relations[child].coverage.partitions.is_proven();
            queue.push_back((child, child_dropped));
            if child_dropped {
                dropped.push(child.clone());
            } else {
                uncertain.push(child.clone());
            }
        }
    }
    Descendants { dropped, uncertain }
}
