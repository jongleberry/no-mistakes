use super::{locator_from_dependency, LocatorGraph, PnpmLocator};
use serde_yaml::Value;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

pub(in super::super) type Importers = BTreeMap<PnpmLocator, Vec<(String, String)>>;
pub(in super::super) type FixedPins = BTreeSet<(PnpmLocator, PnpmLocator)>;
pub(super) type Matches = BTreeMap<PnpmLocator, BTreeSet<PnpmLocator>>;

#[derive(Default)]
pub(super) struct References {
    pub(super) fixed: FixedPins,
    pub(super) forward: Matches,
    pub(super) backward: Matches,
}

impl References {
    pub(super) fn fixed_slot(
        &self,
        is_new: bool,
        name: &Value,
        value: &Value,
        next: &Value,
    ) -> bool {
        let (before, after) = if is_new { (next, value) } else { (value, next) };
        let name = name.as_str().unwrap_or_default();
        locator_from_dependency(name, before)
            .zip(locator_from_dependency(name, after))
            .is_some_and(|pair| self.fixed.contains(&pair))
    }
}

// A package can have many simultaneous peer contexts. Pair only resolutions
// reached through the same workspace alias or the same parent dependency.
pub(super) fn references(
    old: &LocatorGraph,
    new: &LocatorGraph,
    before: &Importers,
    after: &Importers,
) -> References {
    let mut pending = VecDeque::new();
    let current: BTreeMap<_, _> = after
        .iter()
        .flat_map(|(key, aliases)| aliases.iter().map(move |alias| (alias, key)))
        .collect();
    for (key, aliases) in before {
        for alias in aliases {
            if let Some(next) = current.get(alias) {
                if key != *next {
                    pending.push_back((key.clone(), (*next).clone()));
                }
            }
        }
    }
    for (key, records) in &old.records {
        if new.records.get(key).is_some_and(|other| records != other) {
            pending.push_back((key.clone(), key.clone()));
        }
    }
    let mut pairs = References::default();
    let mut visited = BTreeSet::new();
    while let Some((left, right)) = pending.pop_front() {
        if left.name != right.name || !visited.insert((left.clone(), right.clone())) {
            continue;
        }
        // An upgraded parent remains a change root, but its dependency slots
        // still pair children whose only difference is a peer binding.
        if left.version == right.version {
            if fixed_peer(old, new, &left, &right) {
                pairs.fixed.insert((left, right));
                continue;
            }
            pairs
                .forward
                .entry(left.clone())
                .or_default()
                .insert(right.clone());
            pairs
                .backward
                .entry(right.clone())
                .or_default()
                .insert(left.clone());
        }
        let (Some(a), Some(b)) = (old.records.get(&left), new.records.get(&right)) else {
            continue;
        };
        for (record, other) in a.iter().zip(b) {
            for field in ["dependencies", "optionalDependencies"] {
                let Some(deps) = record.get(field).and_then(serde_yaml::Value::as_mapping) else {
                    continue;
                };
                for (name, value) in deps {
                    let Some(next) = other.get(field).and_then(|map| map.get(name)) else {
                        continue;
                    };
                    let name = name.as_str().unwrap_or_default();
                    if value != next {
                        if let (Some(child), Some(replacement)) = (
                            locator_from_dependency(name, value),
                            locator_from_dependency(name, next),
                        ) {
                            pending.push_back((child, replacement));
                        }
                    }
                }
            }
        }
    }
    pairs
}

// A suffix edit can contradict the actual snapshot dependency. Keep the
// carrier as a change root when only one top-level version token differs
// and the two identical records still pin that peer to one side.
fn fixed_peer(old: &LocatorGraph, new: &LocatorGraph, a: &PnpmLocator, b: &PnpmLocator) -> bool {
    let Some(records) = old.records.get(a) else {
        return false;
    };
    if a == b || new.records.get(b) != Some(records) {
        return false;
    }
    records.iter().any(|record| {
        ["dependencies", "optionalDependencies"]
            .into_iter()
            .filter_map(|field| record.get(field)?.as_mapping())
            .flatten()
            .filter_map(|(name, pin)| Some((name.as_str()?, pin.as_str()?)))
            .any(|(name, pin)| {
                let (left, right) = (&a.peer_context, &b.peer_context);
                changed_pin(left, right, name, pin) || changed_pin(right, left, name, pin)
            })
    })
}

// Compare the entire peer slot, including its nested context. An ordinary
// dependency with the same name as a nested peer proves nothing about it.
fn changed_pin(left: &str, right: &str, name: &str, pin: &str) -> bool {
    let Some((prefix, suffix)) = left.split_once(&format!("({name}@{pin})")) else {
        return false;
    };
    let context = &pin[pin.find('(').unwrap_or(pin.len())..];
    prefix.matches('(').count() == prefix.matches(')').count()
        && right
            .strip_prefix(&format!("{prefix}({name}@"))
            .and_then(|rest| rest.strip_suffix(&format!("{context}){suffix}")))
            .is_some_and(|version| !version.is_empty() && !version.contains(['(', ')', '@']))
}
