// no-mistakes-disable-file test-correspondence: production module for the tests subcommand under src/tests/
use super::{fallback_warning, AssetChange, JsonAssetChanges, Warning};
use crate::tests::{ImpactEdgeDetail, ImpactReason};
use no_mistakes::codebase::dependencies::graph::{DepGraph, EdgeKind, GraphFiles, NodeId};
use no_mistakes::codebase::ts_source::{json_key_uses::JsonKeyUseIndex, relative_slash_path};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};

type KeyUsers = BTreeMap<PathBuf, Vec<String>>;

#[derive(Default)]
pub(in crate::tests) struct JsonAssetSelection {
    by_asset: BTreeMap<PathBuf, KeyUsers>,
    pub(in crate::tests) warnings: Vec<Warning>,
}

impl JsonAssetChanges {
    pub(in crate::tests) fn select(
        &self,
        root: &Path,
        graph: &DepGraph,
        files: &GraphFiles,
    ) -> JsonAssetSelection {
        let mut selection = JsonAssetSelection {
            warnings: self.warnings.clone(),
            ..Default::default()
        };
        for asset in &self.assets {
            match self.uses.as_deref().filter(|_| !asset.keys.is_empty()) {
                Some(index) => match key_users(root, asset, index, graph, files) {
                    Ok(users) => {
                        selection.by_asset.insert(asset.file.clone(), users);
                    }
                    Err(reason) => selection.warnings.push(fallback_warning(
                        relative_slash_path(root, &asset.file),
                        &reason,
                    )),
                },
                None => {
                    selection
                        .by_asset
                        .insert(asset.file.clone(), BTreeMap::new());
                }
            }
        }
        selection
    }
}

fn key_users(
    root: &Path,
    asset: &AssetChange,
    index: &JsonKeyUseIndex,
    graph: &DepGraph,
    files: &GraphFiles,
) -> Result<KeyUsers, String> {
    let literal_scope = asset_literal_scope(graph, &asset.file);
    let mut keys_by_spelling: HashMap<&str, Vec<&str>> = HashMap::new();
    for key in &asset.keys {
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
            let calls = uses.calls.iter().filter_map(|(accessor, value)| {
                asset.accessors.contains(accessor).then_some(value)
            });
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
    if let Some(key) = asset
        .keys
        .iter()
        .find(|key| !key.added && !used_keys.contains(key.name.as_str()))
    {
        return Err(format!("no static use of changed key {:?}", key.name));
    }
    Ok(users)
}

fn asset_literal_scope(graph: &DepGraph, asset: &Path) -> BTreeSet<PathBuf> {
    let mut scope = BTreeSet::new();
    for (consumer, kind) in graph
        .dependents_of_node(&NodeId::file(asset))
        .into_iter()
        .flatten()
    {
        if !matches!(kind, EdgeKind::AssetImport | EdgeKind::Resource) {
            continue;
        }
        scope.extend(consumer.as_file().map(Path::to_path_buf));
        scope.extend(
            graph
                .dependents_of_node(consumer)
                .into_iter()
                .flatten()
                .filter_map(|(importer, kind)| match kind {
                    EdgeKind::Import
                    | EdgeKind::DynamicImport
                    | EdgeKind::ConditionalDynamicImport
                    | EdgeKind::Require
                    | EdgeKind::WorkspaceImport => importer.as_file().map(Path::to_path_buf),
                    _ => None,
                }),
        );
    }
    scope
}

impl JsonAssetSelection {
    pub(in crate::tests) fn seed_files<'a>(
        &'a self,
        asset: &'a Path,
    ) -> impl Iterator<Item = (&'a Path, Option<&'a [String]>)> {
        let users = self.by_asset.get(asset);
        users
            .into_iter()
            .flatten()
            .map(|(path, keys)| (path.as_path(), Some(keys.as_slice())))
            .chain(users.is_none().then_some((asset, None)))
    }
}

pub(in crate::tests) fn describe_seed(reason: &mut ImpactReason, keys: Option<&[String]>) {
    if let Some(keys) = keys {
        reason.path.insert(0, reason.changed_file.clone());
        reason.via.insert(0, "asset".to_string());
        reason.via_details.insert(
            0,
            Some(ImpactEdgeDetail::JsonAssetKey {
                keys: keys.to_vec(),
            }),
        );
    }
}
