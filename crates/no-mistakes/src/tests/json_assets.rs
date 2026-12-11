// no-mistakes-disable-file test-correspondence: production module for the tests subcommand under src/tests/
use super::changed_files::{has_explicit_diff_source, ChangedFiles};
use super::config_invalidation::{apply_unified_hunks, reconstruct_modified_sources};
use super::diff_parser::DiffFileStatus;
use super::prepared_plan::revisions::RevisionSources;
use super::{PlanArgs, Warning};
use anyhow::{ensure, Context, Result};
use no_mistakes::codebase::ts_source::json_key_uses::JsonKeyUseIndex;
use no_mistakes::codebase::ts_source::{relative_slash_path, SourceStore};
use no_mistakes::config::v2::schema::TestPlanJsonAsset;
use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

mod keys;
pub(super) mod selection;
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
    keys: Vec<ChangedKey>,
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
            match asset_keys(args, collected, sources, revisions, path, policy) {
                Ok(keys) => changes.assets.push(AssetChange {
                    file: path.clone(),
                    accessors: policy.accessors.iter().cloned().collect(),
                    keys,
                }),
                Err(error) => changes
                    .warnings
                    .push(fallback_warning(relative, &format!("{error:#}"))),
            }
        }
        let keys: HashSet<_> = changes
            .assets
            .iter()
            .flat_map(|asset| &asset.keys)
            .flat_map(|key| key.spellings.iter().cloned())
            .collect();
        if !keys.is_empty() {
            let accessors = changes
                .assets
                .iter()
                .flat_map(|asset| asset.accessors.iter().cloned())
                .collect();
            changes.uses = Some(Arc::new(JsonKeyUseIndex::new(keys, accessors)));
        }
        changes
    }
}

fn asset_keys(
    args: &PlanArgs,
    collected: &ChangedFiles,
    sources: &SourceStore,
    revisions: &RevisionSources,
    path: &Path,
    policy: &TestPlanJsonAsset,
) -> Result<Vec<ChangedKey>> {
    let mut patches = collected
        .diff_files
        .iter()
        .filter(|diff| diff.path == path || diff.old_path.as_deref() == Some(path));
    let patch = patches.next().context("no unified diff for the asset")?;
    ensure!(
        patches.next().is_none(),
        "multiple unified diff entries for the asset"
    );
    ensure!(
        patch.status == DiffFileStatus::Modified,
        "asset path was added, removed, renamed, or copied"
    );
    let explicit = has_explicit_diff_source(args);
    let from_git = collected.git_files.iter().any(|file| file == path);
    ensure!(
        !(explicit && from_git),
        "asset occurs in both Git and explicit diff inputs"
    );

    let record_key = policy.record_key.as_deref().unwrap_or("id");
    if from_git {
        let after = revisions
            .read_git_diff_head(path)
            .context("cannot read the Git diff endpoint")?;
        let before = apply_unified_hunks(&after, patch, true)?;
        return keys::changed_keys(&before, &after, record_key);
    }
    let checkout = sources
        .read_path(path)
        .context("cannot read the checkout asset")?;
    let (before, after) = reconstruct_modified_sources(&checkout, patch)?;
    keys::changed_keys(&before, &after, record_key)
}

fn fallback_warning(file: String, reason: &str) -> Warning {
    Warning {
        r#type: "json-asset-key-fallback".to_string(),
        message: format!("Using whole-file test selection for {file}: {reason}."),
        file,
        line: None,
    }
}
