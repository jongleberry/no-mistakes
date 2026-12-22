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
            let mut query = a.clone();
            query.unknown_alternative |= b.unknown_alternative;
            query.starts.extend_from_slice(&b.starts);
            query.starts.sort_unstable();
            query.starts.dedup();
            query.binds = merge_binds(&a.binds, &b.binds);
            query.texts = merge_texts(&a.texts, &b.texts);
            query.callees.extend(b.callees.clone());
            query.generated.extend(b.generated.clone());
            return Handle::Query(query);
        }
        (Handle::Query(_), _) => return weaken(left),
        (_, Handle::Query(_)) => return weaken(right),
        (
            Handle::Text { id, text: left },
            Handle::Text {
                text: right, ..
            },
        ) => {
            // Both branches keep their own compositions as alternatives; a
            // violation in any of them is checked. The binding identity is the
            // same local either way, so the earlier id represents it.
            let mut text = left.clone();
            text.union(right);
            return Handle::Text { id: *id, text };
        }
        (Handle::Builder(left), Handle::Builder(right)) => {
            let mut builder = left.clone();
            builder.text.union(&right.text);
            return Handle::Builder(builder);
        }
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

/// Two branches each keep their own text and origins: a violation in either is
/// reported. Identical renderings dedup so loops still reach a fixpoint.
fn merge_texts(
    left: &BTreeMap<u32, Vec<super::text::Text>>,
    right: &BTreeMap<u32, Vec<super::text::Text>>,
) -> BTreeMap<u32, Vec<super::text::Text>> {
    let mut merged = left.clone();
    for (start, texts) in right {
        let alternatives = merged.entry(*start).or_default();
        for text in texts {
            if !alternatives.contains(text) {
                alternatives.push(text.clone());
            }
        }
    }
    merged
}
