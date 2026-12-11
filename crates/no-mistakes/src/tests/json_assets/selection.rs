// no-mistakes-disable-file test-correspondence: production module for the tests subcommand under src/tests/
use super::uses::{key_users, KeyUsers};
use super::{fallback_warning, JsonAssetChanges, Warning};
use crate::tests::plan::{impact_reason_label, resource_edge_detail, slash_node_name, PathParents};
use crate::tests::{ImpactEdgeDetail, ImpactReason, TestPlan};
use no_mistakes::codebase::dependencies::graph::{DepGraph, EdgeKind, GraphFiles, NodeId};
use no_mistakes::codebase::ts_source::relative_slash_path;
use std::collections::{BTreeMap, HashSet, VecDeque};
use std::path::Path;

#[derive(Default)]
pub(in crate::tests) struct JsonAssetSelection {
    narrowed: BTreeMap<String, KeyUsers>,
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
            let Some(keys) = &asset.keys else { continue };
            let relative = relative_slash_path(root, &asset.file);
            let users = match self.uses.as_deref() {
                Some(index) if !keys.is_empty() => {
                    key_users(root, asset, keys, index, graph, files)
                }
                _ => Ok(KeyUsers::new()),
            };
            match users {
                Ok(users) => {
                    selection.narrowed.insert(relative, users);
                }
                Err(reason) => selection.warnings.push(fallback_warning(relative, &reason)),
            }
        }
        selection
    }
}

impl JsonAssetSelection {
    /// Filter the ordinary plan after group selection so key evidence cannot
    /// add tests through a synthetic edge or refill a configured group limit.
    pub(in crate::tests) fn narrow_plan(&self, root: &Path, graph: &DepGraph, plan: &mut TestPlan) {
        if self.narrowed.is_empty() || plan.selected_tests.is_empty() {
            return;
        }
        let witnesses: BTreeMap<_, _> = self
            .narrowed
            .iter()
            .map(|(asset, users)| (asset.as_str(), (users, witness_paths(graph, users))))
            .collect();
        let mut removed = HashSet::new();
        plan.selected_tests.retain_mut(|test| {
            if test.reasons.is_empty() {
                return true;
            }
            let test_path = crate::config::resolve(root, Path::new(&test.test_file));
            let node = NodeId::file(&test_path);
            test.reasons.retain_mut(|reason| {
                let Some((users, parents)) = witnesses.get(reason.changed_file.as_str()) else {
                    return true;
                };
                if reason.via.first().is_none_or(|edge| edge != "asset") {
                    return true;
                }
                replace_asset_reason(root, graph, &node, users, parents, reason)
            });
            if test.reasons.is_empty() {
                removed.insert(test.test_file.clone());
                return false;
            }
            true
        });
        let mut removed_so_far = HashSet::new();
        for group in &mut plan.groups {
            group.selected.retain(|file| {
                if removed.contains(file) {
                    removed_so_far.insert(file.clone());
                    return false;
                }
                true
            });
            group.remaining += removed_so_far.len();
        }
    }
}

fn witness_paths(graph: &DepGraph, users: &KeyUsers) -> PathParents {
    let mut pending: VecDeque<_> = users.keys().map(NodeId::file).collect();
    let mut seen: HashSet<_> = pending.iter().cloned().collect();
    let mut parents = PathParents::new();
    while let Some(node) = pending.pop_front() {
        for (dependent, kind) in graph.dependents_of_node(&node).into_iter().flatten() {
            if *kind != EdgeKind::SymbolImportUnknown && seen.insert(dependent.clone()) {
                parents.insert(dependent.clone(), (node.clone(), *kind));
                pending.push_back(dependent.clone());
            }
        }
    }
    parents
}

fn replace_asset_reason(
    root: &Path,
    graph: &DepGraph,
    node: &NodeId,
    users: &KeyUsers,
    parents: &PathParents,
    reason: &mut ImpactReason,
) -> bool {
    let mut current = node;
    let mut path = vec![slash_node_name(current, root)];
    let mut via = Vec::new();
    let mut details = Vec::new();
    while let Some((parent, kind)) = parents.get(current) {
        path.push(slash_node_name(parent, root));
        via.push(impact_reason_label(*kind).to_owned());
        details.push(resource_edge_detail(graph, current, parent, *kind, root));
        current = parent;
    }
    let Some(keys) = current.as_file().and_then(|file| users.get(file)) else {
        return false;
    };
    path.push(reason.changed_file.clone());
    via.push("asset".to_owned());
    details.push(Some(ImpactEdgeDetail::JsonAssetKey { keys: keys.clone() }));
    path.reverse();
    via.reverse();
    details.reverse();
    reason.path = path;
    reason.via = via;
    reason.via_details = details;
    true
}
