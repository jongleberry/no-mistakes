use crate::changed_files::ChangedFiles;
use crate::prepared_plan::revisions::RevisionSources;
use no_mistakes_core::codebase::ts_source::json_key_uses::JsonKeyUseIndex;
use no_mistakes_core::codebase::ts_source::{relative_slash_path, SourceStore};
use no_mistakes_core::config::v2::schema::TestPlanJsonAsset;
use no_mistakes_core::tests::{PlanArgs, Warning};
use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

#[doc(hidden)]
pub mod diff;
mod join;
mod keys;
mod selection;
pub mod uses;
use keys::ChangedKey;
pub use selection::JsonAssetSelection;

#[derive(Default)]
#[doc(hidden)]
pub struct JsonAssetChanges {
    assets: Vec<AssetChange>,
    #[doc(hidden)]
    pub uses: Option<Arc<JsonKeyUseIndex>>,
    warnings: Vec<Warning>,
}

struct AssetChange {
    policy: TestPlanJsonAsset,
    file: PathBuf,
    accessors: HashSet<String>,
    keys: Option<Vec<ChangedKey>>,
    trace_readers: bool,
}

impl JsonAssetChanges {
    #[doc(hidden)]
    pub fn prepare(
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
            || !crate::prepared_plan::javascript_dependency_framework(args.framework)
        {
            return changes;
        }
        let mut joins = join::Joins {
            root,
            args,
            collected,
            sources,
            revisions,
            tables: BTreeMap::new(),
        };
        let patterns: Vec<_> = policies
            .iter()
            .map(|(pattern, policy)| {
                let matcher = globset::GlobBuilder::new(pattern)
                    .literal_separator(true)
                    .build()
                    .ok()
                    .map(|glob| glob.compile_matcher());
                (pattern, matcher, policy)
            })
            .collect();
        for path in &collected.files {
            if path.extension().and_then(|ext| ext.to_str()) != Some("json") {
                continue;
            }
            let relative = relative_slash_path(root, path);
            let mut matches = patterns.iter().flat_map(|(source, pattern, policy)| {
                let primary = (*source == &relative
                    || pattern
                        .as_ref()
                        .is_some_and(|glob| glob.is_match(&relative)))
                .then_some((*policy, None));
                let steps = policy
                    .key_join
                    .iter()
                    .enumerate()
                    .filter(|(_, step)| step.file == relative)
                    .map(|(index, _)| (*policy, Some(index)));
                primary.into_iter().chain(steps)
            });
            let Some((policy, start)) = matches.next() else {
                continue;
            };
            if matches.any(|other| other != (policy, start)) {
                changes.warnings.push(fallback_warning(
                    relative,
                    "multiple JSON asset policies apply",
                ));
                continue;
            }
            let (keys, trace_readers) = match joins.keys(path, policy, start) {
                Ok((keys, trace)) => (Some(keys), trace),
                Err(error) => {
                    changes
                        .warnings
                        .push(fallback_warning(relative, &format!("{error:#}")));
                    (None, false)
                }
            };
            changes.assets.push(AssetChange {
                policy: policy.clone(),
                file: path.clone(),
                accessors: policy.accessors.iter().cloned().collect(),
                keys,
                trace_readers,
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
            .filter(|asset| asset.trace_readers)
            .flat_map(|asset| asset.accessors.iter().cloned())
            .collect();
        if changes.assets.iter().any(|asset| asset.trace_readers) {
            let assets = changes
                .assets
                .iter()
                .filter(|asset| asset.trace_readers)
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
