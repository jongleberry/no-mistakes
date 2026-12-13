use super::{locator_from_dependency, reverse_closure, ChangedLocator, LocatorGraph, PnpmLocator};
use serde_yaml::Value;
use std::collections::{BTreeMap, BTreeSet};

mod context;
use context::{bindings, equivalent, modifiers};

pub(super) fn collect_changes(
    graph: &mut LocatorGraph,
    other: &LocatorGraph,
    is_new: bool,
    changes: &mut Vec<ChangedLocator>,
    pairs: &super::pairs::Matches,
    declared: &BTreeSet<&str>,
) {
    let reverse = &mut graph.reverse;
    let mut covered = BTreeMap::<_, BTreeSet<_>>::new();
    // v9 package metadata belongs to the base locator, independently of
    // whether the snapshot shares its key or carries a peer suffix.
    let mut roots: BTreeSet<_> = graph
        .metadata
        .iter()
        .filter(|(key, value)| other.metadata.get(*key) != Some(*value))
        .map(|(key, _)| key)
        .collect();
    for (key, records) in &graph.records {
        if other.records.get(key) == Some(records) {
            continue;
        }
        let mut matched = false;
        for candidate in pairs.get(key).into_iter().flatten() {
            let Some(values) = other.records.get(candidate) else {
                continue;
            };
            let (rebound, ambiguous) = rebound_peers(key, records, candidate, values, declared);
            if ambiguous || !equivalent(key, records, candidate, values) {
                // Include peer probes in the parent's closure. An unmatched
                // peer must not force fallback when the parent is traceable.
                covered.entry(key).or_default().extend(rebound);
                roots.insert(key);
                continue;
            }
            matched = true;
            for child in rebound {
                // A peer in a child's suffix can also be an ordinary dependency
                // of this parent. Only prune the parent's own changed binding.
                let binding = (child.name.as_str(), child.version.as_str());
                if bindings(&key.peer_context).is_some_and(|set| set.contains(&binding))
                    && bindings(&candidate.peer_context).is_some_and(|set| !set.contains(&binding))
                {
                    if let Some(parents) = reverse.get_mut(&child) {
                        parents.remove(key);
                    }
                }
                // Both versions can already exist in the lockfile. Rebinding
                // still affects direct peer imports even without a package diff.
                changes.push(ChangedLocator {
                    closure: BTreeSet::from([child.clone()]),
                    locator: child,
                    is_new,
                });
            }
        }
        if !matched {
            roots.insert(key);
        }
    }
    changes.extend(roots.into_iter().map(|key| ChangedLocator {
        locator: key.clone(),
        closure: {
            let mut closure = reverse_closure(reverse, vec![key.clone()]);
            closure.extend(covered.remove(key).into_iter().flatten());
            closure
        },
        is_new,
    }));
}

pub(in crate::lockfile::pnpm::impact) fn changed_peers(
    old: &str,
    new: &str,
) -> Option<BTreeSet<String>> {
    let (old_base, old_suffix) = old.split_at(old.find('(').unwrap_or(old.len()));
    let (new_base, new_suffix) = new.split_at(new.find('(').unwrap_or(new.len()));
    if old_base != new_base
        || old_suffix == new_suffix
        || !modifiers(old_suffix).eq(modifiers(new_suffix))
    {
        return None;
    }
    let old = bindings(old_suffix)?;
    let new = bindings(new_suffix)?;
    let names: BTreeSet<_> = old
        .symmetric_difference(&new)
        .map(|(name, _)| name.to_string())
        .collect();
    (!names.is_empty()).then_some(names)
}

fn declared_change(old: &str, new: &str, declared: &BTreeSet<&str>) -> bool {
    changed_peers(old, new)
        .is_some_and(|names| names.iter().all(|name| declared.contains(name.as_str())))
}

// Compare references even if both resolved snapshots survive. Their records
// can be identical on both sides while a parent switches between them.
fn rebound_peers(
    key: &PnpmLocator,
    records: &[Value],
    candidate: &PnpmLocator,
    values: &[Value],
    declared: &BTreeSet<&str>,
) -> (BTreeSet<PnpmLocator>, bool) {
    // Auto-installed peers have no direct importer to trace. Keep the carrier
    // as a root and its peer edge intact, even for a nested dependency slot.
    let mut ambiguous =
        key != candidate && !declared_change(&key.peer_context, &candidate.peer_context, declared);
    let mut peers = BTreeSet::new();
    let mut add = |old: &str, new: &str| {
        let before = bindings(old).unwrap_or_default();
        let after = bindings(new).unwrap_or_default();
        for &(name, version) in before.difference(&after) {
            peers.insert(resolved_peer(name, version, records));
        }
    };
    add(&key.peer_context, &candidate.peer_context);
    for (record, other) in records.iter().zip(values) {
        for field in ["dependencies", "optionalDependencies"] {
            let Some(deps) = record.get(field).and_then(Value::as_mapping) else {
                continue;
            };
            for (name, value) in deps {
                let Some(old) = value.as_str() else { continue };
                let Some(new) = other
                    .get(field)
                    .and_then(|deps| deps.get(name))
                    .and_then(Value::as_str)
                else {
                    continue;
                };
                let (a, left) = old.split_at(old.find('(').unwrap_or(old.len()));
                let (b, right) = new.split_at(new.find('(').unwrap_or(new.len()));
                if a == b && left != right {
                    // A rearrangement can preserve the flattened bindings.
                    // Keep the parent as a root when attribution is ambiguous.
                    if !declared_change(left, right, declared) {
                        ambiguous = true;
                    }
                    add(left, right);
                }
            }
        }
    }
    (peers, ambiguous)
}

// Reverse edges include the peer's own context. Reuse the graph's locator
// parser to remove precisely the edge recorded for this parent.
fn resolved_peer(name: &str, version: &str, records: &[Value]) -> PnpmLocator {
    records
        .iter()
        .flat_map(|record| {
            ["dependencies", "optionalDependencies"]
                .into_iter()
                .filter_map(move |field| record.get(field)?.get(name))
        })
        .filter_map(|value| locator_from_dependency(name, value))
        .find(|child| child.name == name && child.version == version)
        .unwrap_or_else(|| PnpmLocator {
            name: name.into(),
            version: version.into(),
            peer_context: String::new(),
        })
}
