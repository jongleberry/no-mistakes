use super::{preserved, FILESYSTEM_RULE_IDS};
use crate::codebase::rules::{
    rule_enabled, RUST_MAX_LINES_PER_FILE, RUST_NO_INLINE_ALLOWS, RUST_NO_INLINE_TESTS,
};
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use no_mistakes_rules_quality::filesystem_candidates::{Inventory, Plans, Scope};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use super::candidate_helpers::{is_rust_path, markdown_inventory_path_allowed};
use crate::codebase::ts_source::VisiblePathSnapshot;

/// The files that the dispatcher gives one rule, for a check task that runs the
/// rule itself.
#[doc(hidden)]
pub fn rule_candidates(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    snapshot: &VisiblePathSnapshot,
    rule_id: &str,
) -> Result<Vec<PathBuf>> {
    let config = config.scoped_for_rule_execution(rule_id, None);
    let index = RuleCandidateIndex::prepare(root, &config, files, snapshot)?;
    Ok(index.candidates(rule_id).to_vec())
}

/// Immutable, request-scoped candidates for every enabled filesystem rule.
///
/// The discovered universe is normalized once, then classified against the
/// prepared per-rule preserved roots in one pass. Rule implementations retain
/// application-specific filtering because some need out-of-scope context files.
pub(super) struct RuleCandidateIndex {
    by_rule: BTreeMap<&'static str, Arc<Vec<PathBuf>>>,
    rust: Arc<Vec<PathBuf>>,
}

impl RuleCandidateIndex {
    pub(super) fn prepare(
        root: &Path,
        config: &NoMistakesConfig,
        files: &[PathBuf],
        snapshot: &VisiblePathSnapshot,
    ) -> Result<Self> {
        Self::prepare_with_inventory(
            root,
            config,
            files,
            &snapshot.tracked_paths_from(files),
            &super::metadata::metadata_files(root, config, files, snapshot),
            Some(
                super::inventory::tracked_inventory_with_markdown_project_roots(
                    root, config, snapshot,
                )?,
            ),
        )
    }

    pub(super) fn prepare_with_inventory(
        root: &Path,
        config: &NoMistakesConfig,
        files: &[PathBuf],
        tracked_files: &[PathBuf],
        metadata_files: &[PathBuf],
        inventory_paths: Option<Arc<Vec<PathBuf>>>,
    ) -> Result<Self> {
        let root = crate::codebase::ts_resolver::normalize_path(root);
        let mut plans = Plans::new();
        for rule_id in FILESYSTEM_RULE_IDS
            .iter()
            .copied()
            .filter(|rule_id| rule_enabled(config, rule_id))
        {
            let class = super::candidate_helpers::classify(
                rule_id,
                config
                    .rule_applications(rule_id)
                    .iter()
                    .any(|rule| rule.applies_to_repository()),
            );
            plans
                .entry(Scope {
                    preserved_roots: preserved::filesystem_rule_preserved_roots(
                        &root, config, rule_id,
                    )?
                    .into_iter()
                    .map(|path| crate::codebase::ts_resolver::normalize_path(&path))
                    .collect(),
                    includes_metadata: class.includes_metadata,
                    tracked_only: class.tracked_only,
                    includes_repository_inventory: class.includes_repository_inventory,
                    inventory_only: class.inventory_only,
                })
                .or_default()
                .push(rule_id);
        }
        let skip = super::super::skip_dir_set(config);
        let mut by_rule = Inventory {
            root: &root,
            files,
            tracked_files,
            metadata_files,
            inventory_paths,
        }
        .classify(
            plans,
            |path, roots| super::super::file_allowed_by_roots_and_skip(&root, &skip, path, roots),
            |path, roots| markdown_inventory_path_allowed(&root, path, roots, &skip),
        );
        // Discovery already reopened explicit includes. Keep those matches for
        // comment analysis even when the ordinary source scope skips a parent.
        let id = super::FORBIDDEN_LINT_SUPPRESSIONS;
        for rule in config
            .rule_applications(id)
            .into_iter()
            .filter(|r| !r.include.is_empty())
        {
            let filter = super::super::path_filter::RulePathFilter::new(&root, config, rule)?;
            let paths = Arc::make_mut(by_rule.entry(id).or_default());
            paths.extend(files.iter().filter(|path| filter.is_match(path)).cloned());
            paths.sort();
            paths.dedup();
        }
        let mut rust = [
            RUST_MAX_LINES_PER_FILE,
            RUST_NO_INLINE_TESTS,
            RUST_NO_INLINE_ALLOWS,
        ]
        .into_iter()
        .filter_map(|rule_id| by_rule.get(rule_id))
        .flat_map(|paths| paths.iter().filter(|path| is_rust_path(path)).cloned())
        .collect::<Vec<_>>();
        rust.sort();
        rust.dedup();
        Ok(Self {
            by_rule,
            rust: Arc::new(rust),
        })
    }

    pub(super) fn candidates(&self, rule_id: &str) -> &[PathBuf] {
        self.by_rule
            .get(rule_id)
            .map(|paths| paths.as_slice())
            .unwrap_or_default()
    }

    pub(super) fn rust_candidates(&self) -> &[PathBuf] {
        &self.rust
    }

    pub(super) fn all_candidates(&self) -> impl Iterator<Item = &PathBuf> {
        self.by_rule.values().flat_map(|paths| paths.iter())
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;
