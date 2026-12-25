use super::{CargoPlanView, SelectedTest};
use crate::tests::configured_plan_candidates::dependency_selection_edge_admissible;
use crate::tests::plan::relative_path;
use no_mistakes::codebase::dependencies::graph::rust_test_facts::RustTestFacts;
use no_mistakes::codebase::dependencies::graph::{DepGraph, EdgeKind, NodeId};
use no_mistakes::fx::PathSet;
use std::collections::{BTreeMap, BTreeSet, HashSet, VecDeque};
use std::path::{Path, PathBuf};
mod proof;

pub(super) struct Traced {
    pub(super) files: HashSet<String>,
    /// Changed files that a binary of their package uses, while none of that
    /// package's integration tests was traced, not counting one that mounts the file.
    pub(super) binary: HashSet<String>,
    /// Changed files that had a unit test of their package, or an integration
    /// test that mounts the file, turned down.
    pub(super) unit_only: PathSet,
    /// The tests of each changed file that only links that add tests lead to.
    pub(super) guessed: BTreeMap<PathBuf, PathSet>,
    /// Changed files that a binary of another package uses, with the packages.
    pub(super) other_binaries: BTreeMap<PathBuf, BTreeSet<PathBuf>>,
}

pub(super) fn collect_traced_changed_files<'a>(
    root: &Path,
    view: &CargoPlanView,
    selected_map: &mut BTreeMap<PathBuf, SelectedTest>,
    dependencies: Vec<SelectedTest>,
    (facts, graph): (&RustTestFacts, &DepGraph),
    changed: impl Iterator<Item = &'a PathBuf>,
) -> Traced {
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
    let mut proof = proof::Proof::new(facts, graph, view);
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
            } else if proof.proves(&path, &resolve(&reason.changed_file)) {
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
    traced.extend(
        tests
            .iter()
            .filter(|p| !facts.source_with_tests(p) && !facts.proves_nothing(p))
            .map(|p| relative_path(root, p)),
    );
    for (test_path, test) in selected_map.iter() {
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
            if proof.proves(test_path, &resolve(&reason.changed_file)) {
                traced.insert(reason.changed_file.clone());
            }
        }
    }
    let mut binary = HashSet::new();
    let mut other_binaries: BTreeMap<PathBuf, BTreeSet<PathBuf>> = BTreeMap::new();
    let mut guessed = BTreeMap::new();
    for file in changed {
        let rel = relative_path(root, file);
        let selected = selected_map
            .iter()
            .filter(|(_, test)| test.reasons.iter().any(|r| r.changed_file == rel));
        let (guesses, reached): (Vec<_>, Vec<_>) = selected
            .map(|(path, _)| path.clone())
            .partition(|test| proof.guesses(test, file));
        guessed.insert(file.clone(), guesses.into_iter().collect());
        if !facts.is_source_file(file) || view.disabled_changes.contains(&rel) {
            continue;
        }
        for package in proof::untested_binaries(facts, proof.users(file), file, &reached) {
            if facts.owner(file) != Some(package.as_path()) {
                other_binaries
                    .entry(file.clone())
                    .or_default()
                    .insert(package);
            } else if traced.remove(&rel) {
                binary.insert(rel.clone());
            }
        }
    }
    Traced {
        files: traced,
        binary,
        unit_only: proof.unit_only,
        guessed,
        other_binaries,
    }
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
            if !dependency_selection_edge_admissible(*kind, depth == 0) {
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
