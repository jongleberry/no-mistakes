use super::{CargoPlanView, SelectedTest};
use crate::tests::configured_plan_candidates::dependency_selection_edge_admissible;
use crate::tests::plan::relative_path;
use no_mistakes::codebase::dependencies::graph::rust_test_facts::RustTestFacts;
use no_mistakes::codebase::dependencies::graph::{DepGraph, EdgeKind, NodeId};
use std::collections::{BTreeMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};

pub(super) fn collect_traced_changed_files(
    root: &Path,
    view: &CargoPlanView,
    selected_map: &mut BTreeMap<PathBuf, SelectedTest>,
    dependencies: Vec<SelectedTest>,
    facts: &RustTestFacts,
    graph: &DepGraph,
) -> HashSet<String> {
    let mut traced = HashSet::new();
    let possible = &facts.computed_fixture_readers;
    let resolve = |file: &String| crate::config::resolve(root, Path::new(file));
    let targets = &view.filtered_discovered.targets_by_path;
    let runnable_candidates: HashSet<_> = view
        .candidate_test_set
        .iter()
        .filter(|path| {
            targets
                .get(*path)
                .is_some_and(|targets| !targets.is_empty())
        })
        .cloned()
        .collect();
    let mut confirmed = crate::fx::FxHashMap::default();
    // The dependency pass precedes direct selection. Preserve its exact
    // runnable reasons on the selected test for both fallback and CI accounting.
    for candidate in dependencies {
        let path = resolve(&candidate.test_file);
        for reason in candidate.reasons {
            if targets.get(&path).is_none_or(Vec::is_empty) {
                continue;
            }
            if let Some(computed) = possible.get(&resolve(&reason.changed_file)) {
                let first_uncertain = reason
                    .path
                    .get(1)
                    .map(resolve)
                    .is_none_or(|p| computed.contains(&p));
                if first_uncertain
                    && !confirmed_reachability(
                        &mut confirmed,
                        &resolve(&reason.changed_file),
                        computed,
                        graph,
                        &runnable_candidates,
                    )
                {
                    continue;
                }
            } else {
                traced.insert(reason.changed_file.clone());
            }
            if let Some(test) = selected_map.get_mut(&path) {
                if !test.reasons.contains(&reason) {
                    test.reasons.push(reason);
                }
            }
        }
    }
    traced.extend(view.disabled_changes.iter().cloned());
    let tests = &view.candidate_test_set;
    traced.extend(tests.iter().map(|p| relative_path(root, p)));
    for (test_path, test) in selected_map {
        for reason in &test.reasons {
            if let Some(readers) = possible.get(&resolve(&reason.changed_file)) {
                let reader = reason.path.get(1).map(resolve);
                let first_uncertain = reader.is_none_or(|file| readers.contains(&file));
                if targets.get(test_path).is_none_or(Vec::is_empty)
                    || (first_uncertain
                        && !confirmed_reachability(
                            &mut confirmed,
                            &resolve(&reason.changed_file),
                            readers,
                            graph,
                            &runnable_candidates,
                        ))
                {
                    continue;
                }
            }
            traced.insert(reason.changed_file.clone());
        }
    }
    traced
}

fn confirmed_reachability(
    cache: &mut crate::fx::FxHashMap<PathBuf, bool>,
    fixture: &Path,
    possible_readers: &crate::fx::PathSet,
    graph: &DepGraph,
    test_candidates: &HashSet<PathBuf>,
) -> bool {
    if let Some(value) = cache.get(fixture) {
        return *value;
    }
    let start = NodeId::file(fixture);
    let mut visited = crate::fx::FxHashSet::default();
    visited.insert(start.clone());
    let mut queue = VecDeque::from([(start, 0usize)]);
    let mut reaches = false;
    while let Some((node, depth)) = queue.pop_front() {
        if depth > 0
            && node
                .as_file()
                .is_some_and(|path| test_candidates.contains(path))
        {
            reaches = true;
            break;
        }
        let Some(neighbors) = graph.dependents_of_node(&node) else {
            continue;
        };
        for (neighbor, kind) in neighbors {
            if !dependency_selection_edge_admissible(*kind) {
                continue;
            }
            if *kind == EdgeKind::Resource
                && (depth > 0
                    || neighbor
                        .as_file()
                        .is_some_and(|path| possible_readers.contains(path)))
            {
                continue;
            }
            if visited.insert(neighbor.clone()) {
                queue.push_back((neighbor.clone(), depth + 1));
            }
        }
    }
    cache.insert(fixture.to_path_buf(), reaches);
    reaches
}
