use super::super::configured_plan_candidates::bfs_path_find_set_from;
use super::super::plan::{impact_reason_label, slash_node_name};
use super::super::{Confidence, ImpactReason, SelectedTest};
use super::{relative_path, DiscoveredTests};
use crate::codebase::dependencies::graph::{DepGraph, NodeId};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

pub(in crate::tests) type Continuations<'a> = Vec<(&'a Path, Option<&'a str>, Option<&'a str>)>;

/// A graph hit normally defers target selection to discovery. Discovery can
/// hide a parent target behind a nested config, so keep explicit owners too.
pub(super) fn restore_targets(
    root: &Path,
    discovered: &DiscoveredTests,
    candidates: &[SelectedTest],
    continuations: Continuations<'_>,
    selected: &mut BTreeMap<PathBuf, SelectedTest>,
) {
    for candidate in candidates {
        let path = crate::config::resolve(root, Path::new(&candidate.test_file));
        let Some(test) = selected.get_mut(&path) else {
            continue;
        };
        let Some(known) = discovered.targets_by_path.get(&path) else {
            continue;
        };
        if candidate
            .targets
            .iter()
            .all(|target| known.contains(target))
        {
            continue;
        }
        if test.targets.is_empty() {
            test.targets.clone_from(known);
        }
        super::super::configured_plan_candidates::merge_selected(test, candidate);
    }
    // Keep the graph's reason and confidence. Discovery may only know the
    // nested config, even though the actual consumer is a parent project.
    for (path, config, name) in continuations {
        let Some(test) = selected.get_mut(path) else {
            continue;
        };
        let Some(known) = discovered.targets_by_path.get(path) else {
            continue;
        };
        let target = crate::codebase::test_discovery::playwright_fallback_target(
            config,
            name,
            &test.test_file,
        );
        if test.targets.is_empty() {
            test.targets.clone_from(known);
        }
        if !test.targets.contains(&target) {
            test.targets.push(target);
        }
    }
}

/// A selected spec can be a prerequisite in a second configuration. Traverse
/// from all consumers, even when an output filter hides the intermediate spec.
pub(super) fn continuation(
    root: &Path,
    graph: &DepGraph,
    discovered: &DiscoveredTests,
    starts: BTreeMap<&PathBuf, BTreeSet<&PathBuf>>,
    via: &str,
    confidence: Confidence,
) -> Vec<SelectedTest> {
    let tests = discovered.tests.iter().cloned().collect();
    let mut selected = Vec::new();
    for (changed, files) in starts {
        let nodes = files.into_iter().map(NodeId::file).collect::<Vec<_>>();
        let (hits, parents) = bfs_path_find_set_from(graph, &nodes, &tests);
        let changed_file = relative_path(root, changed);
        for (test, edges) in hits {
            let Some(file) = test.as_file() else { continue };
            if file == changed {
                continue;
            }
            let mut path = vec![slash_node_name(&test, root)];
            let mut current = &test;
            while let Some((parent, _)) = parents.get(current) {
                path.push(slash_node_name(parent, root));
                current = parent;
            }
            path.push(changed_file.clone());
            path.reverse();
            let mut labels = vec![via.to_string()];
            labels.extend(edges.iter().map(|kind| impact_reason_label(*kind).into()));
            let reason = ImpactReason {
                changed_file: changed_file.clone(),
                path,
                via_details: vec![None; labels.len()],
                via: labels,
            };
            selected.push(SelectedTest {
                kind: None,
                native_scope: Default::default(),
                test_file: relative_path(root, file),
                confidence: confidence.min(super::super::plan::path_confidence(&edges)),
                reasons: vec![reason],
                targets: discovered
                    .targets_by_path
                    .get(file)
                    .cloned()
                    .unwrap_or_default(),
            });
        }
    }
    selected
}
