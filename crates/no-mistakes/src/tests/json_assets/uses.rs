// no-mistakes-disable-file test-correspondence: production module for the tests subcommand under src/tests/
use super::{AssetChange, ChangedKey};
use no_mistakes::codebase::dependencies::graph::{DepGraph, EdgeKind, GraphFiles, NodeId};
use no_mistakes::codebase::ts_source::{
    json_key_uses::{Binding, JsonKeyUseIndex},
    relative_slash_path,
};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};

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
            let mut matched = BTreeSet::new();
            for (accessor, observed) in &uses.accessors {
                if !asset.accessors.contains(&accessor.name) {
                    continue;
                }
                let bound = reads_asset(graph, index, &asset.file, file, accessor.binding.clone());
                if bound == Some(false) {
                    continue;
                }
                let name = &accessor.name;
                let relative = relative_slash_path(root, file);
                if bound.is_none() || observed.escaped {
                    return Err(format!(
                        "untraceable reference to accessor {name:?} in {relative}"
                    ));
                }
                if observed.dynamic {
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

/// Follow the graph's resolved module targets. The local symbol is meaningful
/// only in its defining file, where catalog references were recorded.
fn reads_asset<'a>(
    graph: &'a DepGraph,
    index: &JsonKeyUseIndex,
    asset: &Path,
    mut file: &'a Path,
    mut binding: Binding,
) -> Option<bool> {
    let mut seen = HashSet::new();
    loop {
        match binding {
            Binding::Local(symbol) => {
                return index.with_uses(file, |uses| uses.assets.read_by(asset, symbol))
            }
            Binding::Import { source, name } => {
                file = graph.resolved_import_file(file, &source)?;
                binding = index.with_uses(file, |uses| uses.exports.get(&name).cloned())??;
                if !seen.insert((file, name)) {
                    return None;
                }
            }
            Binding::Unresolved => return None,
        }
    }
}
