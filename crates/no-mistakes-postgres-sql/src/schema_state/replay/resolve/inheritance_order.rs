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

pub(in crate::schema_state::replay) struct Descendants {
    pub(in crate::schema_state::replay) dropped: Vec<RelationKey>,
    pub(in crate::schema_state::replay) uncertain: Vec<RelationKey>,
}

pub(in crate::schema_state::replay) fn drop_descendant_closure(
    state: &SchemaState,
    root: RelationKey,
    include_inheritance: bool,
) -> Descendants {
    let mut queue = vec![(root.clone(), true)];
    let mut dropped = vec![root];
    let mut uncertain = Vec::<RelationKey>::new();
    let mut cursor = 0;
    while cursor < queue.len() {
        let (parent, parent_dropped) = queue[cursor].clone();
        cursor += 1;
        let children: Vec<_> = state
            .relations
            .iter()
            .filter(|(rel_key, rel)| {
                !dropped.contains(rel_key)
                    && !uncertain.contains(rel_key)
                    && (rel.partition_of.as_ref() == Some(&parent)
                        || (include_inheritance && rel.inherited_from.contains(&parent)))
            })
            .map(|(rel_key, rel)| {
                (
                    rel_key.clone(),
                    parent_dropped && rel.coverage.partitions.is_proven(),
                )
            })
            .collect();
        for (child, child_dropped) in children {
            queue.push((child.clone(), child_dropped));
            if child_dropped {
                dropped.push(child);
            } else {
                uncertain.push(child);
            }
        }
    }
    Descendants { dropped, uncertain }
}

pub(in crate::schema_state::replay) fn descendant_closure(
    state: &SchemaState,
    root: RelationKey,
    include_inheritance: bool,
) -> Vec<RelationKey> {
    let mut result = vec![root];
    let mut cursor = 0;
    while cursor < result.len() {
        let parent = result[cursor].clone();
        cursor += 1;
        let children: Vec<_> = state
            .relations
            .iter()
            .filter(|(rel_key, rel)| {
                !result.contains(rel_key)
                    && (rel.partition_of.as_ref() == Some(&parent)
                        || (include_inheritance && rel.inherited_from.contains(&parent)))
            })
            .map(|(rel_key, _)| rel_key.clone())
            .collect();
        result.extend(children);
    }
    result
}
