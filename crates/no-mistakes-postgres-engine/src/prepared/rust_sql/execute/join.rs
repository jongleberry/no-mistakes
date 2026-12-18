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
    if let Handle::Query(query) = handle {
        let mut query = query.clone();
        query.unknown_alternative = true;
        query.binds.fill(None);
        return Handle::Query(query);
    }
    let ids = scope::transaction_ids(handle);
    if ids.is_empty() {
        Handle::Unknown
    } else {
        Handle::Ambiguous { ids }
    }
}

fn disagree(left: &Handle, right: &Handle) -> Handle {
    match (left, right) {
        (Handle::Query(a), Handle::Query(b)) => {
            let mut query = a.clone();
            query.unknown_alternative |= b.unknown_alternative;
            query.starts.extend_from_slice(&b.starts);
            query.starts.sort_unstable();
            query.starts.dedup();
            query.binds = merge_binds(&a.binds, &b.binds);
            return Handle::Query(query);
        }
        (Handle::Query(_), _) => return weaken(left),
        (_, Handle::Query(_)) => return weaken(right),
        _ => {}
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

fn merge_binds(left: &[Option<String>], right: &[Option<String>]) -> Vec<Option<String>> {
    let len = left.len().max(right.len());
    (0..len)
        .map(|index| match (left.get(index), right.get(index)) {
            (Some(Some(before)), Some(Some(after))) if before == after => Some(before.clone()),
            _ => None,
        })
        .collect()
}
