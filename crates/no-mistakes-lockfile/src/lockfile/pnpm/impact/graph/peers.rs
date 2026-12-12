use super::{reverse_closure, ChangedLocator, LocatorGraph, PnpmLocator};
use serde_yaml::Value;
use std::collections::BTreeSet;

// Keep the exact context for graph traversal. Compare individual bindings so
// nested contexts do not turn an unchanged enclosing peer into a seed.
fn bindings(context: &str) -> Option<BTreeSet<(&str, &str)>> {
    context
        .split(['(', ')'])
        .filter(|part| !part.is_empty())
        .map(|part| {
            let (name, version) = part.rsplit_once('@')?;
            (!name.is_empty() && !version.is_empty()).then_some((name, version))
        })
        .collect()
}

pub(in super::super) fn changed_peers(old: &str, new: &str) -> Option<BTreeSet<String>> {
    let (old_base, old_suffix) = old.split_at(old.find('(').unwrap_or(old.len()));
    let (new_base, new_suffix) = new.split_at(new.find('(').unwrap_or(new.len()));
    if old_base != new_base || old_suffix == new_suffix {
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

pub(super) fn collect_changes(
    graph: &mut LocatorGraph,
    other: &LocatorGraph,
    is_new: bool,
    changes: &mut Vec<ChangedLocator>,
) {
    let reverse = &mut graph.reverse;
    let mut roots = Vec::new();
    for (key, records) in &graph.records {
        if other.records.get(key) == Some(records) {
            continue;
        }
        let base = PnpmLocator {
            peer_context: String::new(),
            ..key.clone()
        };
        let counterpart = other
            .records
            .range(base..)
            .take_while(|(candidate, _)| {
                candidate.name == key.name && candidate.version == key.version
            })
            .find(|(candidate, values)| {
                (*candidate == key
                    || (!other.records.contains_key(key)
                        && !graph.records.contains_key(*candidate)))
                    && equivalent(key, records, candidate, values)
            });
        if let Some((candidate, _)) = counterpart {
            // A peer version is also recorded as an ordinary snapshot edge.
            // Cut only that binding, leaving genuine transitive edges intact.
            let old = bindings(&key.peer_context).unwrap_or_default();
            let new = bindings(&candidate.peer_context).unwrap_or_default();
            for &(name, version) in old.difference(&new) {
                let child = PnpmLocator {
                    name: name.into(),
                    version: version.into(),
                    peer_context: String::new(),
                };
                if let Some(parents) = reverse.get_mut(&child) {
                    parents.remove(key);
                }
                // Both versions can already exist in the lockfile. Rebinding
                // still affects direct peer imports even without a package diff.
                changes.push(ChangedLocator {
                    closure: BTreeSet::from([child.clone()]),
                    locator: child,
                    is_new,
                });
            }
        } else {
            roots.push(key);
        }
    }
    changes.extend(roots.into_iter().map(|key| ChangedLocator {
        locator: key.clone(),
        closure: reverse_closure(reverse, vec![key.clone()]),
        is_new,
    }));
}

fn equivalent(a: &PnpmLocator, left: &[Value], b: &PnpmLocator, right: &[Value]) -> bool {
    if a != b && changed_peers(&a.peer_context, &b.peer_context).is_none() {
        return false;
    }
    normalized(a, left) == normalized(b, right)
}

fn normalized(key: &PnpmLocator, records: &[Value]) -> Vec<Value> {
    let peers = bindings(&key.peer_context).unwrap_or_default();
    let mut records = records.to_vec();
    for record in &mut records {
        for field in ["dependencies", "optionalDependencies"] {
            let Some(deps) = record.get_mut(field).and_then(Value::as_mapping_mut) else {
                continue;
            };
            for (name, value) in deps {
                let (Some(name), Some(version)) = (name.as_str(), value.as_str()) else {
                    continue;
                };
                let (base, suffix) = version.split_at(version.find('(').unwrap_or(version.len()));
                if peers.contains(&(name, base)) {
                    *value = Value::Null;
                } else if !suffix.is_empty() && bindings(suffix).is_some() {
                    *value = Value::String(base.into());
                }
            }
        }
    }
    records
}
