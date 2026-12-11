// no-mistakes-disable-file test-correspondence: production module for the tests subcommand under src/tests/
use super::changed_files::ChangedFiles;
use super::prepared_plan::revisions::RevisionSources;
use super::{PlanArgs, Warning};
use no_mistakes::codebase::ts_source::json_key_uses::JsonKeyUseIndex;
use no_mistakes::codebase::ts_source::{relative_slash_path, SourceStore};
use no_mistakes::config::v2::schema::TestPlanJsonAsset;
use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

mod diff;
mod keys;
pub(super) mod selection;
mod uses;
use keys::ChangedKey;
pub(super) use selection::JsonAssetSelection;

#[derive(Default)]
pub(super) struct JsonAssetChanges {
    assets: Vec<AssetChange>,
    pub(super) uses: Option<Arc<JsonKeyUseIndex>>,
    warnings: Vec<Warning>,
}

struct AssetChange {
    file: PathBuf,
    accessors: HashSet<String>,
    keys: Option<Vec<ChangedKey>>,
}

impl JsonAssetChanges {
    pub(super) fn prepare(
        args: &PlanArgs,
        root: &Path,
        policies: &BTreeMap<String, TestPlanJsonAsset>,
        collected: &ChangedFiles,
        sources: &SourceStore,
        revisions: &RevisionSources,
    ) -> Self {
        let mut changes = Self::default();
        if policies.is_empty()
            || args.direct_test_owner
            || !super::prepared_plan::javascript_dependency_framework(args.framework)
        {
            return changes;
        }
        for path in &collected.files {
            if path.extension().and_then(|ext| ext.to_str()) != Some("json") {
                continue;
            }
            let relative = relative_slash_path(root, path);
            let Some(policy) = policies.get(&relative) else {
                continue;
            };
            let keys = match diff::asset_keys(args, collected, sources, revisions, path, policy) {
                Ok(keys) => Some(keys),
                Err(error) => {
                    changes
                        .warnings
                        .push(fallback_warning(relative, &format!("{error:#}")));
                    None
                }
            };
            changes.assets.push(AssetChange {
                file: path.clone(),
                accessors: policy.accessors.iter().cloned().collect(),
                keys,
            });
        }
        let keys: HashSet<_> = changes
            .assets
            .iter()
            .filter_map(|asset| asset.keys.as_ref())
            .flatten()
            .flat_map(|key| key.spellings.iter().cloned())
            .collect();
        let accessors: HashSet<_> = changes
            .assets
            .iter()
            .filter(|asset| asset.keys.as_ref().is_none_or(|keys| !keys.is_empty()))
            .flat_map(|asset| asset.accessors.iter().cloned())
            .collect();
        if !keys.is_empty() || !accessors.is_empty() {
            let assets = changes
                .assets
                .iter()
                .filter(|asset| asset.keys.as_ref().is_some_and(|keys| !keys.is_empty()))
                .map(|asset| asset.file.clone())
                .collect();
            changes.uses = Some(Arc::new(JsonKeyUseIndex::new(keys, accessors, assets)));
        }
        changes
    }
}

fn fallback_warning(file: String, reason: &str) -> Warning {
    Warning {
        r#type: "json-asset-key-fallback".to_string(),
        message: format!("Using whole-file test selection for {file}: {reason}."),
        file,
        line: None,
    }
}
