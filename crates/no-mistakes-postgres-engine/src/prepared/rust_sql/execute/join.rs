//! Joins one name when branches disagree, without dropping the slot.

use super::scope::{self, Handle};
use std::collections::{BTreeMap, BTreeSet};

pub(super) fn changed_names(
    before: &[BTreeMap<String, Handle>],
    after: &[BTreeMap<String, Handle>],
) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    for scopes in [before, after] {
        for scope in scopes {
            names.extend(scope.keys().cloned());
        }
    }
    names.retain(|name| scope::lookup(before, name) != scope::lookup(after, name));
    names
}

pub(super) fn stacks(
    left: &[BTreeMap<String, Handle>],
    right: &[BTreeMap<String, Handle>],
) -> Vec<BTreeMap<String, Handle>> {
    let len = left.len().min(right.len());
    (0..len)
        .map(|index| join_level(&left[index], &right[index]))
        .collect()
}

fn join_level(
    left: &BTreeMap<String, Handle>,
    right: &BTreeMap<String, Handle>,
) -> BTreeMap<String, Handle> {
    let mut joined = BTreeMap::new();
    let names: BTreeSet<&String> = left.keys().chain(right.keys()).collect();
    for name in names {
        match (left.get(name), right.get(name)) {
            (Some(before), Some(after)) if before == after => {
                joined.insert(name.clone(), before.clone());
            }
            (before, after) => {
                let (handle, _) = replacement(before, after);
                joined.insert(name.clone(), handle);
            }
        }
    }
    joined
}

/// Disagreement never deletes the slot. Query origins stay so the await is visible.
pub(super) fn replacement(left: Option<&Handle>, right: Option<&Handle>) -> (Handle, Vec<u32>) {
    let ids = changed_transactions(left, right);
    let handle = match (left, right) {
        (Some(handle), None) | (None, Some(handle)) => weaken(handle),
        (Some(left), Some(right)) => disagree(left, right),
        (None, None) => Handle::Unknown,
    };
    (handle, ids)
}

fn weaken(handle: &Handle) -> Handle {
    let starts = starts_of(handle);
    if !starts.is_empty() {
        let cleared = vec![None; binds_of(handle).len()];
        return query_handle(&starts, &cleared);
    }
    let ids = scope::transaction_ids(handle);
    if ids.is_empty() {
        Handle::Unknown
    } else {
        Handle::Ambiguous { ids }
    }
}

fn disagree(left: &Handle, right: &Handle) -> Handle {
    let mut starts = starts_of(left);
    for start in starts_of(right) {
        if !starts.contains(&start) {
            starts.push(start);
        }
    }
    if !starts.is_empty() {
        return query_handle(&starts, &merge_binds(binds_of(left), binds_of(right)));
    }
    let mut ids = scope::transaction_ids(left);
    ids.extend(scope::transaction_ids(right));
    ids.sort_unstable();
    ids.dedup();
    if ids.is_empty() {
        Handle::Unknown
    } else {
        Handle::Ambiguous { ids }
    }
}

fn changed_transactions(left: Option<&Handle>, right: Option<&Handle>) -> Vec<u32> {
    let left_ids: BTreeSet<u32> = left
        .map(scope::transaction_ids)
        .unwrap_or_default()
        .into_iter()
        .collect();
    let right_ids: BTreeSet<u32> = right
        .map(scope::transaction_ids)
        .unwrap_or_default()
        .into_iter()
        .collect();
    if left_ids == right_ids {
        Vec::new()
    } else {
        left_ids.union(&right_ids).copied().collect()
    }
}

fn query_handle(starts: &[u32], binds: &[Option<String>]) -> Handle {
    if starts.len() == 1 {
        Handle::Query {
            start: starts[0],
            binds: binds.to_vec(),
        }
    } else {
        Handle::Queries {
            starts: starts.to_vec(),
            binds: binds.to_vec(),
        }
    }
}

fn starts_of(handle: &Handle) -> Vec<u32> {
    match handle {
        Handle::Query { start, .. } => vec![*start],
        Handle::Queries { starts, .. } => starts.clone(),
        _ => Vec::new(),
    }
}

fn binds_of(handle: &Handle) -> &[Option<String>] {
    match handle {
        Handle::Query { binds, .. } | Handle::Queries { binds, .. } => binds,
        _ => &[],
    }
}

fn merge_binds(left: &[Option<String>], right: &[Option<String>]) -> Vec<Option<String>> {
    let len = left.len().max(right.len());
    (0..len)
        .map(|index| match (left.get(index), right.get(index)) {
            (Some(Some(before)), Some(Some(after))) if before == after => Some(before.clone()),
            _ => None,
        })
        .collect()
}
