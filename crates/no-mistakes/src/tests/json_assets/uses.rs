// no-mistakes-disable-file test-correspondence: production module for the tests subcommand under src/tests/
use super::{AssetChange, ChangedKey};
use no_mistakes::codebase::dependencies::graph::{DepGraph, EdgeKind, GraphFiles, NodeId};
use no_mistakes::codebase::ts_source::{
    json_key_uses::{JsonKeyUseIndex, JsonKeyUses},
    relative_slash_path,
};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};

mod binding;
use binding::{export_binding, reads_asset, ReadBinding};

pub(super) type KeyUsers = BTreeMap<PathBuf, Vec<String>>;

pub(super) fn key_users(
    root: &Path,
    asset: &AssetChange,
    keys: &[ChangedKey],
    index: &JsonKeyUseIndex,
    graph: &DepGraph,
    files: &GraphFiles,
) -> Result<KeyUsers, String> {
    for (consumer, kind) in graph
        .dependents_of_node(&NodeId::file(&asset.file))
        .into_iter()
        .flatten()
    {
        let Some(file) = consumer.as_file() else {
            continue;
        };
        match kind {
            EdgeKind::AssetImport
                if consumer.as_symbol().is_none()
                    && index.with_uses(file, |uses| {
                        uses.assets.traced_by(&asset.file, &asset.accessors)
                    }) == Some(true) => {}
            EdgeKind::AssetImport | EdgeKind::Resource => {
                return Err(format!(
                    "untraceable catalog access in {}",
                    relative_slash_path(root, file)
                ))
            }
            _ => {}
        }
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
    for file in files
        .indexable()
        .iter()
        .filter(|_| !asset.accessors.is_empty())
    {
        let Some(matched) = index.with_uses(file, |uses| {
            file_keys(root, asset, index, graph, file, uses, &keys_by_spelling)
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

fn file_keys<'a>(
    root: &Path,
    asset: &AssetChange,
    index: &JsonKeyUseIndex,
    graph: &DepGraph,
    file: &Path,
    uses: &JsonKeyUses,
    keys_by_spelling: &HashMap<&str, Vec<&'a str>>,
) -> Result<BTreeSet<&'a str>, String> {
    for source in &uses.escaped_namespaces {
        let Some(target) = graph.resolved_import_file(file, source) else {
            continue;
        };
        let mut readers = asset
            .accessors
            .iter()
            .map(String::as_str)
            .chain(["default"]);
        if readers.any(|name| {
            export_binding(index, target, name).is_some_and(|binding| {
                reads_asset(graph, index, &asset.file, target, binding).is_reader()
            })
        }) {
            return Err(format!(
                "untraceable catalog namespace in {}",
                relative_slash_path(root, file)
            ));
        }
    }
    let mut matched = BTreeSet::new();
    for (accessor, observed) in &uses.accessors {
        let bound = reads_asset(graph, index, &asset.file, file, accessor.binding.clone());
        let escape = match bound {
            ReadBinding::Ordinary => observed.escaped,
            ReadBinding::Derived => observed.called,
            ReadBinding::Other => continue,
            ReadBinding::Unknown => {
                if !asset.accessors.contains(&accessor.name) {
                    continue;
                }
                true
            }
        };
        let name = &accessor.name;
        if escape {
            let relative = relative_slash_path(root, file);
            return Err(format!(
                "untraceable reference to accessor {name:?} in {relative}"
            ));
        }
        if bound != ReadBinding::Ordinary {
            continue;
        }
        if observed.dynamic {
            let relative = relative_slash_path(root, file);
            return Err(format!("dynamic key passed to {name:?} in {relative}"));
        }
        matched.extend(
            observed
                .keys
                .iter()
                .filter_map(|key| keys_by_spelling.get(key.as_str()))
                .flatten()
                .copied(),
        );
    }
    Ok(matched)
}
