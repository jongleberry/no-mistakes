// no-mistakes-disable-file test-correspondence: production module for the tests subcommand under src/tests/
use super::{AssetChange, ChangedKey};
use no_mistakes::codebase::dependencies::graph::{DepGraph, EdgeKind, GraphFiles, NodeId};
use no_mistakes::codebase::ts_source::{json_key_uses::JsonKeyUseIndex, relative_slash_path};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};

pub(super) type KeyUsers = BTreeMap<PathBuf, Vec<String>>;

pub(super) fn fallback_users(
    asset: &AssetChange,
    index: &JsonKeyUseIndex,
    files: &GraphFiles,
) -> KeyUsers {
    if asset.accessors.is_empty() {
        return KeyUsers::new();
    }
    files
        .indexable()
        .iter()
        .filter(|file| {
            // A parse failure can hide a caller, including one behind a computed import.
            index
                .with_uses(file, |uses| {
                    uses.calls
                        .keys()
                        .chain(&uses.dynamic)
                        .chain(&uses.escaped)
                        .any(|name| asset.accessors.contains(name))
                })
                .unwrap_or(true)
        })
        .map(|file| (file.clone(), Vec::new()))
        .collect()
}

pub(super) fn key_users(
    root: &Path,
    asset: &AssetChange,
    keys: &[ChangedKey],
    index: &JsonKeyUseIndex,
    graph: &DepGraph,
    files: &GraphFiles,
) -> Result<KeyUsers, String> {
    let asset_edges = graph.dependents_of_node(&NodeId::file(&asset.file));
    let direct_users = asset_edges
        .into_iter()
        .flatten()
        .filter(|(_, kind)| matches!(kind, EdgeKind::AssetImport | EdgeKind::Resource));
    let mut literal_scope = BTreeSet::new();
    for (consumer, kind) in direct_users {
        let Some(file) = consumer.as_file() else {
            continue;
        };
        if *kind == EdgeKind::Resource
            || consumer.as_symbol().is_some()
            || !index
                .with_uses(file, |uses| {
                    uses.assets.traced_by(&asset.file, &asset.accessors)
                })
                .unwrap_or(false)
        {
            return Err(format!(
                "untraceable catalog access in {}",
                relative_slash_path(root, file)
            ));
        }
        literal_scope.insert(file);
        literal_scope.extend(
            graph
                .dependents_of_node(consumer)
                .into_iter()
                .flatten()
                .filter_map(|(importer, kind)| match kind {
                    EdgeKind::Import
                    | EdgeKind::DynamicImport
                    | EdgeKind::ConditionalDynamicImport
                    | EdgeKind::Require
                    | EdgeKind::WorkspaceImport => importer.as_file(),
                    _ => None,
                }),
        );
    }
    let mut keys_by_spelling: HashMap<&str, Vec<&str>> = HashMap::new();
    for key in keys {
        for spelling in &key.spellings {
            keys_by_spelling
                .entry(spelling)
                .or_default()
                .push(&key.name);
        }
    }
    let mut users = KeyUsers::new();
    let mut used_keys = BTreeSet::new();
    // Configured calls can reach a locale catalog through a computed import.
    // Unqualified literals require an import link to the catalog.
    for file in files.indexable() {
        let allow_literals = literal_scope.contains(file.as_path());
        if !allow_literals && asset.accessors.is_empty() {
            continue;
        }
        let Some(matched) = index.with_uses(file, |uses| {
            if let Some(accessor) = uses
                .escaped
                .iter()
                .find(|name| asset.accessors.contains(*name))
            {
                return Err(format!(
                    "untraceable reference to accessor {accessor:?} in {}",
                    relative_slash_path(root, file)
                ));
            }
            if let Some(accessor) = uses
                .dynamic
                .iter()
                .find(|name| asset.accessors.contains(*name))
            {
                return Err(format!(
                    "dynamic key passed to {accessor:?} in {}",
                    relative_slash_path(root, file)
                ));
            }
            let literals = allow_literals
                .then_some(&uses.literals)
                .into_iter()
                .flatten();
            let calls = uses
                .calls
                .iter()
                .filter(|(accessor, _)| asset.accessors.contains(*accessor))
                .flat_map(|(_, keys)| keys);
            Ok(literals
                .chain(calls)
                .filter_map(|spelling| keys_by_spelling.get(spelling.as_str()))
                .flatten()
                .copied()
                .collect::<BTreeSet<_>>())
        }) else {
            return Err(format!(
                "cannot analyze key uses in {}",
                relative_slash_path(root, file)
            ));
        };
        let matched = matched?;
        if !matched.is_empty() {
            used_keys.extend(matched.iter().copied());
            users.insert(
                file.clone(),
                matched.into_iter().map(str::to_owned).collect(),
            );
        }
    }
    if let Some(key) = keys
        .iter()
        .find(|key| !key.added && !used_keys.contains(key.name.as_str()))
    {
        return Err(format!("no static use of changed key {:?}", key.name));
    }
    Ok(users)
}
