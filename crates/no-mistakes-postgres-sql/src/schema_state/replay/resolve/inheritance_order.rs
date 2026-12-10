use crate::schema_state::SchemaState;
use std::collections::{btree_map::Entry, BTreeMap, BTreeSet, VecDeque};

type RelationKey = (String, String);

pub(in crate::schema_state::replay) fn inheritance_order<'a>(
    state: &'a SchemaState,
    root: &'a RelationKey,
) -> Vec<RelationKey> {
    let children = inheritance_children(state, true);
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

fn inheritance_children(
    state: &SchemaState,
    include_inheritance: bool,
) -> BTreeMap<&RelationKey, Vec<&RelationKey>> {
    #[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
    tests::SCANS.set(tests::SCANS.get() + 1);
    let mut children = BTreeMap::new();
    for (key, relation) in &state.relations {
        let inherited = include_inheritance
            .then_some(relation.inherited_from.iter())
            .into_iter()
            .flatten();
        for parent in relation.partition_of.iter().chain(inherited) {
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
    roots: Vec<RelationKey>,
    include_inheritance: bool,
) -> Descendants {
    let feasible = super::super::dependencies::possible_partition_descendants(state, roots.clone());
    let children = inheritance_children(state, include_inheritance);
    let mut seen: BTreeSet<_> = roots.iter().cloned().collect();
    let mut queue: VecDeque<_> = roots.into_iter().map(|root| (root, true)).collect();
    let mut dropped = Vec::new();
    let mut uncertain = Vec::new();
    while let Some((parent, parent_dropped)) = queue.pop_front() {
        for &child in children.get(&parent).into_iter().flatten() {
            if seen.insert(child.clone()) {
                let proven = state.relations[child].coverage.partitions.is_proven();
                queue.push_back((child.clone(), parent_dropped && proven));
            }
        }
        if parent_dropped {
            dropped.push(parent);
        } else {
            uncertain.push(parent);
        }
    }
    let represented = dropped
        .iter()
        .chain(&uncertain)
        .collect::<std::collections::BTreeSet<_>>();
    let extra = feasible
        .into_iter()
        .filter(|key| !represented.contains(key) && state.relations.contains_key(key))
        .collect::<Vec<_>>();
    uncertain.extend(extra);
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

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
