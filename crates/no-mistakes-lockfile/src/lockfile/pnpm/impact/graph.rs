mod pairs;
pub(super) use pairs::FixedPins;
mod peers;
#[cfg(test)]
mod peers_tests;
use super::PnpmLocator;
use crate::lockfile::pnpm::{split_name_version, yaml_key_to_string, PnpmImporterDependency};
pub(super) use peers::changed_peers;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

pub(super) struct ChangedLocator {
    pub(super) locator: PnpmLocator,
    pub(super) closure: BTreeSet<PnpmLocator>,
    pub(super) is_new: bool,
}

pub(super) fn changed_locator_closures(
    old: &str,
    new: &str,
    before: &pairs::Importers,
    after: &pairs::Importers,
    declared: &super::importer_changes::Declared<'_>,
) -> (Vec<ChangedLocator>, FixedPins) {
    let mut old = locator_graph(old);
    let mut new = locator_graph(new);
    let mut out = Vec::new();
    let pairs = pairs::references(&old, &new, before, after);
    peers::collect_changes(&mut old, &new, false, &mut out, &pairs.forward, declared);
    peers::collect_changes(
        &mut new,
        &old,
        true,
        &mut out,
        &pairs.backward,
        &declared.reversed(),
    );
    (out, pairs.fixed)
}

#[derive(Default)]
struct LocatorGraph {
    metadata: BTreeMap<PnpmLocator, serde_yaml::Value>,
    records: BTreeMap<PnpmLocator, Vec<serde_yaml::Value>>,
    reverse: BTreeMap<PnpmLocator, BTreeSet<PnpmLocator>>,
}
fn locator_graph(content: &str) -> LocatorGraph {
    let Ok(docs) = super::super::documents::load_documents(content) else {
        return LocatorGraph::default();
    };
    let Some(root) = docs.project() else {
        return LocatorGraph::default();
    };
    let mut graph = LocatorGraph::default();
    for section in ["packages", "snapshots"] {
        let Some(records) = root.get(section).and_then(serde_yaml::Value::as_mapping) else {
            continue;
        };
        for (key, value) in records {
            let Some(parent) = locator_from_key(&yaml_key_to_string(key)) else {
                continue;
            };
            if section == "packages" && root.get("snapshots").is_some() {
                graph.metadata.insert(parent.clone(), value.clone());
            } else {
                graph
                    .records
                    .entry(parent.clone())
                    .or_default()
                    .push(value.clone());
            }
            if section == "snapshots" {
                add_snapshot_base_package_edge(&mut graph, &parent);
            }
            add_dependency_edges(&mut graph, &parent, value);
        }
    }
    graph
}

/// In v9 each peer-specific snapshot depends on its base package metadata.
fn add_snapshot_base_package_edge(graph: &mut LocatorGraph, snapshot: &PnpmLocator) {
    if snapshot.peer_context.is_empty() {
        return;
    }
    graph
        .reverse
        .entry(PnpmLocator {
            name: snapshot.name.clone(),
            version: snapshot.version.clone(),
            peer_context: String::new(),
        })
        .or_default()
        .insert(snapshot.clone());
}
fn add_dependency_edges(graph: &mut LocatorGraph, parent: &PnpmLocator, value: &serde_yaml::Value) {
    for field in ["dependencies", "optionalDependencies", "peerDependencies"] {
        let Some(dependencies) = value.get(field).and_then(serde_yaml::Value::as_mapping) else {
            continue;
        };
        for (name, version) in dependencies {
            if let Some(child) = locator_from_dependency(&yaml_key_to_string(name), version) {
                graph
                    .reverse
                    .entry(child)
                    .or_default()
                    .insert(parent.clone());
            }
        }
    }
}
fn reverse_closure(
    reverse: &BTreeMap<PnpmLocator, BTreeSet<PnpmLocator>>,
    roots: Vec<PnpmLocator>,
) -> BTreeSet<PnpmLocator> {
    let mut found: BTreeSet<_> = roots.into_iter().collect();
    let mut queue: VecDeque<_> = found.iter().cloned().collect();
    while let Some(locator) = queue.pop_front() {
        if let Some(parents) = reverse.get(&locator) {
            for parent in parents {
                if found.insert(parent.clone()) {
                    queue.push_back(parent.clone());
                }
            }
        }
    }
    found
}
fn locator_from_key(key: &str) -> Option<PnpmLocator> {
    let (name, version) = split_name_version(key);
    let peer_context = peer_context(key, name, version);
    (!name.is_empty() && !version.is_empty()).then_some(PnpmLocator {
        name: name.to_string(),
        version: version.to_string(),
        peer_context,
    })
}
fn peer_context(key: &str, name: &str, version: &str) -> String {
    if let Some(start) = key.find('(') {
        return key[start..].to_string();
    }
    // pnpm v5/v6 encode peer contexts as `/name/version_peer@version`.
    key.strip_prefix('/')
        .unwrap_or(key)
        .strip_prefix(name)
        .and_then(|suffix| {
            suffix
                .strip_prefix('@')
                .or_else(|| suffix.strip_prefix('/'))
        })
        .and_then(|suffix| suffix.strip_prefix(version))
        .and_then(|suffix| suffix.strip_prefix('_'))
        .unwrap_or_default()
        .to_string()
}
fn locator_from_dependency(name: &str, value: &serde_yaml::Value) -> Option<PnpmLocator> {
    let version = value
        .as_str()
        .map(str::to_owned)
        .or_else(|| value.get("version").map(yaml_key_to_string))
        .or_else(|| {
            let scalar = yaml_key_to_string(value);
            (!scalar.is_empty()).then_some(scalar)
        })?;
    locator_from_key(&version).or_else(|| locator_from_key(&format!("{name}@{version}")))
}

pub(super) fn env_changed_package_names(old: &str, new: &str) -> BTreeSet<String> {
    let old_records = env_package_records(old);
    let new_records = env_package_records(new);
    old_records
        .keys()
        .chain(new_records.keys())
        .filter(|key| old_records.get(*key) != new_records.get(*key))
        .map(|key| split_name_version(key).0)
        .filter(|name| !name.is_empty())
        .map(str::to_string)
        .collect()
}
fn env_package_records(content: &str) -> BTreeMap<String, Vec<serde_yaml::Value>> {
    let mut records: BTreeMap<String, Vec<serde_yaml::Value>> = BTreeMap::new();
    if let Ok(docs) = super::super::documents::load_documents(content) {
        for (key, value) in docs.env_package_maps().flatten() {
            records
                .entry(yaml_key_to_string(key))
                .or_default()
                .push(value.clone());
        }
    }
    records
}

pub(super) fn dependency_locator(dependency: &PnpmImporterDependency) -> Option<PnpmLocator> {
    let name = dependency
        .resolution_name
        .as_deref()
        .unwrap_or(&dependency.alias);
    locator_from_key(&dependency.version)
        .or_else(|| locator_from_key(&format!("{name}@{}", dependency.version)))
}
