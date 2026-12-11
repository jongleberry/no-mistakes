// no-mistakes-disable-file test-correspondence: production module for the tests subcommand under src/tests/
use super::uses::{fallback_users, key_users, KeyUsers};
use super::{fallback_warning, JsonAssetChanges, Warning};
use crate::tests::{ImpactEdgeDetail, ImpactReason};
use no_mistakes::codebase::dependencies::graph::{DepGraph, GraphFiles};
use no_mistakes::codebase::ts_source::relative_slash_path;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

struct AssetSelection {
    users: KeyUsers,
    whole_file: bool,
}

#[derive(Default)]
pub(in crate::tests) struct JsonAssetSelection {
    by_asset: BTreeMap<PathBuf, AssetSelection>,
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
            let index = self.uses.as_deref();
            let matched = match (&asset.keys, index) {
                (Some(keys), Some(index)) if !keys.is_empty() => {
                    match key_users(root, asset, keys, index, graph, files) {
                        Ok(users) => Some(users),
                        Err(reason) => {
                            selection.warnings.push(fallback_warning(
                                relative_slash_path(root, &asset.file),
                                &reason,
                            ));
                            None
                        }
                    }
                }
                (Some(_), _) => Some(KeyUsers::new()),
                (None, _) => None,
            };
            let whole_file = matched.is_none();
            let users = matched.unwrap_or_else(|| {
                index.map_or_else(KeyUsers::new, |index| fallback_users(asset, index, files))
            });
            selection
                .by_asset
                .insert(asset.file.clone(), AssetSelection { users, whole_file });
        }
        selection
    }
}

impl JsonAssetSelection {
    pub(in crate::tests) fn seed_files<'a>(
        &'a self,
        asset: &'a Path,
    ) -> impl Iterator<Item = (&'a Path, Option<&'a [String]>)> {
        let selection = self.by_asset.get(asset);
        let whole_file = selection.is_none_or(|selection| selection.whole_file);
        whole_file.then_some((asset, None)).into_iter().chain(
            selection
                .into_iter()
                .flat_map(|selection| &selection.users)
                .map(|(path, keys)| (path.as_path(), Some(keys.as_slice()))),
        )
    }
}

pub(in crate::tests) fn describe_seed(reason: &mut ImpactReason, keys: Option<&[String]>) {
    if let Some(keys) = keys {
        reason.path.insert(0, reason.changed_file.clone());
        reason.via.insert(0, "asset".to_string());
        reason.via_details.insert(
            0,
            (!keys.is_empty()).then(|| ImpactEdgeDetail::JsonAssetKey {
                keys: keys.to_vec(),
            }),
        );
    }
}
