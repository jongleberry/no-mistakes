//! Joins one name when branches disagree, without dropping the slot.

use super::scope::{self, Handle};
use std::collections::{BTreeMap, BTreeSet};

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
                let handle = replacement(before, after);
                joined.insert(name.clone(), handle);
            }
        }
    }
    joined
}

/// Disagreement never deletes the slot. Query origins stay so the await is visible.
fn replacement(left: Option<&Handle>, right: Option<&Handle>) -> Handle {
    match (left, right) {
        (Some(handle), None) | (None, Some(handle)) => weaken(handle),
        (Some(left), Some(right)) => disagree(left, right),
        (None, None) => Handle::Unknown,
    }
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
            let mut merged_starts: BTreeMap<u32, bool> = BTreeMap::new();
            for &(start, ord_only) in a.starts.iter().chain(&b.starts) {
                merged_starts
                    .entry(start)
                    .and_modify(|prev| *prev &= ord_only)
                    .or_insert(ord_only);
            }
            let one_side_ordering_only = a.all_ordering_only() != b.all_ordering_only();
            let binds = if one_side_ordering_only {
                vec![None; a.binds.len().max(b.binds.len())]
            } else {
                merge_binds(&a.binds, &b.binds)
            };
            return Handle::Query(super::prove::Query {
                starts: merged_starts.into_iter().collect(),
                binds,
                unknown_alternative: a.unknown_alternative || b.unknown_alternative,
                weakened_by_ordering_only: a.weakened_by_ordering_only
                    || b.weakened_by_ordering_only
                    || one_side_ordering_only,
            });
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

fn merge_binds(left: &[Option<String>], right: &[Option<String>]) -> Vec<Option<String>> {
    let len = left.len().max(right.len());
    (0..len)
        .map(|index| match (left.get(index), right.get(index)) {
            (Some(Some(before)), Some(Some(after))) if before == after => Some(before.clone()),
            _ => None,
        })
        .collect()
}
