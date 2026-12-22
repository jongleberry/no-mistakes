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
    // A parameter reads as its text on either side of the join: one parameter
    // hole that keeps the parameter's binding id. Two different parameters
    // then keep both holes as alternatives with no shared identity, exactly
    // like any other pair of differing compositions.
    let left_text = input_text(left);
    let right_text = input_text(right);
    let left = left_text.as_ref().unwrap_or(left);
    let right = right_text.as_ref().unwrap_or(right);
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
                id: right_id,
                text: right,
            },
        ) => {
            // Both branches keep their own compositions as alternatives; a
            // violation in any of them is checked. The binding identity survives
            // only when both sides agree on it: a branch that rebinds the local
            // means a bind before the branch can no longer match one after it.
            let mut text = left.clone();
            text.union(right);
            let id = if id == right_id { *id } else { None };
            return Handle::Text { id, text };
        }
        (Handle::Builder(left), Handle::Builder(right)) => {
            let mut builder = left.clone();
            builder.text.union(&right.text);
            return Handle::Builder(builder);
        }
        // One side opaque never erases the proven composition: the known text
        // stays as an alternative and an unknown one covers the opaque side.
        // The unknown alternative renders without origins, so it gives no
        // finding on its own. The identity drops: the value may be the opaque
        // reassignment, so a bind before the branch cannot match one after it.
        (Handle::Text { text, .. }, _) if opaque(right) => {
            let mut text = text.clone();
            text.union(&super::text::Text::unknown());
            return Handle::Text { id: None, text };
        }
        (_, Handle::Text { text, .. }) if opaque(left) => {
            let mut text = text.clone();
            text.union(&super::text::Text::unknown());
            return Handle::Text { id: None, text };
        }
        (Handle::Builder(builder), _) if opaque(right) => {
            let mut builder = builder.clone();
            builder.text.union(&super::text::Text::unknown());
            return Handle::Builder(builder);
        }
        (_, Handle::Builder(builder)) if opaque(left) => {
            let mut builder = builder.clone();
            builder.text.union(&super::text::Text::unknown());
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

/// Anything without a composition of its own: a rebound value, an ambiguous
/// transaction slot or a fully unknown one.
fn opaque(handle: &Handle) -> bool {
    !matches!(
        handle,
        Handle::Text { .. } | Handle::Builder(_) | Handle::Query(_)
    )
}

/// A parameter handle as text; every other handle stays as it is.
fn input_text(handle: &Handle) -> Option<Handle> {
    if !matches!(handle, Handle::Input { .. }) {
        return None;
    }
    super::text::handle_text(handle).map(|(id, text)| Handle::Text { id, text })
}
