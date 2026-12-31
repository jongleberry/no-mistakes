//! Share candidate vectors for rules with equal scopes. The host supplies the prepared inventory and path policy.

use std::borrow::Cow;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

#[derive(Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Scope {
    pub preserved_roots: Vec<PathBuf>,
    pub includes_metadata: bool,
    pub tracked_only: bool,
    pub includes_repository_inventory: bool,
    pub inventory_only: bool,
}

pub type Plans = BTreeMap<Scope, Vec<&'static str>>;

pub struct Inventory<'a> {
    pub root: &'a Path,
    pub files: &'a [PathBuf],
    pub tracked_files: &'a [PathBuf],
    pub metadata_files: &'a [PathBuf],
    pub inventory_paths: Option<Arc<Vec<PathBuf>>>,
}

impl Inventory<'_> {
    pub fn classify(
        self,
        plans: Plans,
        source_allowed: impl Fn(&Path, &[PathBuf]) -> bool,
        document_allowed: impl Fn(&Path, &[PathBuf]) -> bool,
    ) -> BTreeMap<&'static str, Arc<Vec<PathBuf>>> {
        let Self {
            root,
            files,
            tracked_files,
            metadata_files,
            inventory_paths,
        } = self;
        let files = normalized_paths(files);
        let tracked_files = normalized_paths(tracked_files);
        let metadata_files = normalized_paths(metadata_files);

        let mut by_rule = BTreeMap::new();

        // Rules with identical effective scopes share one candidate vector.
        for (
            Scope {
                preserved_roots,
                includes_metadata,
                tracked_only,
                includes_repository_inventory,
                inventory_only,
            },
            rule_ids,
        ) in plans
        {
            let universe = if includes_metadata {
                metadata_files.as_ref()
            } else if tracked_only {
                tracked_files.as_ref()
            } else {
                files.as_ref()
            };
            let allowed = |path: &PathBuf| source_allowed(path, &preserved_roots);
            let shared = if inventory_only {
                Arc::new(
                    inventory_paths
                        .as_ref()
                        .map(|paths| paths.as_slice())
                        .unwrap_or_default()
                        .iter()
                        // Markdown's tracked repository inventory must honor
                        // both its configured project roots and every source
                        // skip directory. Unlike source discovery, tracked
                        // docs are never retained merely because a project
                        // root happens to sit below a skipped directory.
                        .filter(|path| document_allowed(path, &preserved_roots))
                        .cloned()
                        .collect(),
                )
            } else if includes_repository_inventory {
                let mut candidates = inventory_paths
                    .as_ref()
                    .map(|paths| paths.as_slice())
                    .unwrap_or_default()
                    .iter()
                    .filter(|path| {
                        no_mistakes_invocation::platform::path::os_path_starts_with(path, root)
                    })
                    .cloned()
                    .collect::<Vec<_>>();
                candidates.extend(universe.iter().filter(|path| allowed(path)).cloned());
                candidates.sort();
                candidates.dedup();
                Arc::new(candidates)
            } else {
                inventory_paths
                    .as_ref()
                    .filter(|inventory| {
                        !includes_metadata
                            && inventory.as_slice() == universe
                            && universe.iter().all(&allowed)
                    })
                    .map(Arc::clone)
                    .unwrap_or_else(|| {
                        Arc::new(
                            universe
                                .iter()
                                .filter(|path| allowed(path))
                                .cloned()
                                .collect(),
                        )
                    })
            };
            for rule_id in rule_ids {
                by_rule.insert(rule_id, Arc::clone(&shared));
            }
        }
        by_rule
    }
}
fn normalized_paths(paths: &[PathBuf]) -> Cow<'_, [PathBuf]> {
    let already_normalized = paths.windows(2).all(|pair| pair[0] < pair[1])
        && paths.iter().all(|path| {
            no_mistakes_invocation::platform::path::plain_os_path_bytes(path).is_some()
                || !path.components().any(|component| {
                    matches!(
                        component,
                        std::path::Component::CurDir | std::path::Component::ParentDir
                    )
                })
        });
    if already_normalized {
        return Cow::Borrowed(paths);
    }
    let mut normalized = paths
        .iter()
        .map(|path| no_mistakes_rule_kernel::paths::normalize_path(path))
        .collect::<Vec<_>>();
    normalized.sort();
    normalized.dedup();
    Cow::Owned(normalized)
}

#[cfg(test)]
mod tests;
