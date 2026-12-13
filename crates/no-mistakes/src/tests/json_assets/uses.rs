use super::{AssetChange, ChangedKey};
use no_mistakes::codebase::dependencies::graph::{DepGraph, EdgeKind, GraphFiles, NodeId};
use no_mistakes::codebase::ts_source::{
    json_key_uses::{Binding, JsonKeyUseIndex, JsonKeyUses},
    relative_slash_path,
};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};

mod binding;
use binding::{module_may_expose_reader, reads_asset, ReadBinding};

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
                if index.with_uses(file, |uses| {
                    // File evidence alone cannot establish which export owns an
                    // asset edge. Require the exact local binding that read it.
                    uses.assets.traced_by(&asset.file, &asset.accessors)
                        && consumer.as_symbol().is_none_or(|(_, name)| {
                            match uses.exports.get(name) {
                                Some(Binding::Local(symbol)) => {
                                    uses.assets.read_by(&asset.file, *symbol)
                                }
                                None => type_only_export(graph, consumer, file),
                                _ => false,
                            }
                        })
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
    let mut reachable = None;
    let mut used_keys = BTreeSet::new();
    for file in files
        .indexable()
        .iter()
        .filter(|_| !asset.accessors.is_empty())
    {
        let Some(matched) = index.with_uses(file, |uses| {
            if uncertain_namespace(graph, index, &asset.file, file, uses, &mut reachable) {
                return Err(format!(
                    "untraceable catalog namespace in {}",
                    relative_slash_path(root, file)
                ));
            }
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

// The graph can attach a conservative asset edge to a type query.
// Only the declaring module's own export edge proves it has no runtime value.
fn type_only_export(graph: &DepGraph, symbol: &NodeId, file: &Path) -> bool {
    let module = NodeId::file(file);
    let mut exports = graph
        .dependents_of_node(symbol)
        .into_iter()
        .flatten()
        .filter(|(source, _)| source == &module);
    matches!(exports.next(), Some((_, EdgeKind::TypeImport))) && exports.next().is_none()
}

fn uncertain_namespace(
    graph: &DepGraph,
    index: &JsonKeyUseIndex,
    asset: &Path,
    file: &Path,
    uses: &JsonKeyUses,
    reachable: &mut Option<HashSet<PathBuf>>,
) -> bool {
    let mut unresolved = uses.dynamic_require;
    for source in &uses.opaque_modules {
        if let Some(target) = graph.resolved_import_file(file, source) {
            if module_may_expose_reader(graph, index, asset, target) {
                return true;
            }
        } else {
            unresolved |= !graph.is_external_node_builtin(file, source);
        }
    }
    // An injected loader or runtime alias can use a spelling missing from
    // the graph. Check reachability only once per affected catalog.
    unresolved
        && reachable
            .get_or_insert_with(|| {
                graph
                    .dependents_of(&[NodeId::file(asset)], None, None)
                    .into_iter()
                    .filter_map(|entry| entry.node.as_file().map(Path::to_path_buf))
                    .collect()
            })
            .contains(file)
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
    let mut matched = BTreeSet::new();
    for (accessor, observed) in &uses.accessors {
        let bound = reads_asset(graph, index, &asset.file, file, accessor.binding.clone());
        let escape = match bound {
            ReadBinding::Ordinary => observed.escaped,
            ReadBinding::Derived { member } => {
                observed.called
                    || observed.escaped && (member || asset.accessors.contains(&accessor.name))
            }
            ReadBinding::OpaqueReader => true,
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
