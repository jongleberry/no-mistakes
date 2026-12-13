use super::{locator_from_dependency, LocatorGraph, PnpmLocator};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

pub(in super::super) type Importers = BTreeMap<PnpmLocator, Vec<(String, String)>>;
pub(super) type Matches = BTreeMap<PnpmLocator, BTreeSet<PnpmLocator>>;

#[derive(Default)]
pub(super) struct References {
    pub(super) forward: Matches,
    pub(super) backward: Matches,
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
