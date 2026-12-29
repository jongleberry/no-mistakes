use super::{
    build_fixture_indexes, intern_file, resolve_fixture_spec, Edge, EdgeKind, NodeId, PathInterner,
};
use crate::codebase::dependencies::graph::DepGraph;
use crate::fx::{fx_map, FxHashMap, FxHashSet, PathSet};
use std::collections::VecDeque;
use std::path::{Path, PathBuf};

/// Seeds from which reverse graph reachability determines which Rust fixture
/// files can affect the current query.
#[derive(Debug, Default)]
pub(crate) struct RustFixtureSeeds {
    pub(crate) nodes: Vec<NodeId>,
    pub(crate) lockfile_packages: FxHashSet<String>,
}

/// Compact per-reader fixture specs retained when full fixture expansion is
/// deferred until the non-fixture graph is available for demand pruning.
#[derive(Default)]
pub(crate) struct DeferredFixtureReaders {
    pub(super) readers: Vec<(PathBuf, PathBuf, Vec<String>)>,
}

impl DeferredFixtureReaders {
    pub(super) fn from_iter<'a>(
        readers: impl Iterator<Item = (&'a Path, &'a Path, &'a [String])>,
    ) -> Self {
        Self {
            readers: readers
                .map(|(file, owner, refs)| (file.to_path_buf(), owner.to_path_buf(), refs.to_vec()))
                .collect(),
        }
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.readers.is_empty()
    }
}

fn package_name_matches(spec: &str, packages: &FxHashSet<String>) -> bool {
    if packages.is_empty() {
        return false;
    }
    if packages.contains(spec) {
        return true;
    }
    if let Some((first, rest)) = spec.split_once('/') {
        if first.starts_with('@') {
            if let Some((second, _)) = rest.split_once('/') {
                return packages.contains(&format!("{first}/{second}"));
            }
            return packages.contains(spec);
        }
        return packages.contains(first);
    }
    false
}

fn expand_reverse_reachable(
    graph: &DepGraph,
    frontier: Vec<NodeId>,
    visited: &mut FxHashSet<NodeId>,
    files: &mut PathSet,
) {
    let mut queue = VecDeque::new();
    for node in frontier {
        if let NodeId::File(path) = &node {
            files.insert(path.as_ref().to_path_buf());
        }
        if visited.insert(node.clone()) {
            queue.push_back(node);
        }
    }
    while let Some(current) = queue.pop_front() {
        if let NodeId::File(path) = &current {
            files.insert(path.as_ref().to_path_buf());
        }
        if let Some(neighbors) = graph.dependents_of_node(&current) {
            for (neighbor, _) in neighbors {
                if visited.insert(neighbor.clone()) {
                    queue.push_back(neighbor.clone());
                }
            }
        }
    }
}

pub(crate) fn materialize_rust_fixture_edges(
    graph: &mut DepGraph,
    root: &Path,
    all_files: &[PathBuf],
    demand: &RustFixtureSeeds,
    sources: &crate::codebase::ts_source::SourceStore,
    interner: &PathInterner,
) {
    let Some(deferred) = graph.rust_test_facts.deferred_fixture_readers.take() else {
        return;
    };
    let has_build_readers = graph.rust_test_facts.compiled.has_build_readers();
    if deferred.is_empty() && !has_build_readers {
        return;
    }

    let mut frontier = demand.nodes.clone();
    // Unreadable Markdown pages warn when any dependent (including a Rust fixture reader) exists.
    for (page, _) in crate::codebase::dependencies::graph::unread_markdown_pages(
        all_files.iter().map(PathBuf::as_path),
        sources,
    ) {
        frontier.push(NodeId::file(page));
    }
    if !demand.lockfile_packages.is_empty() {
        for (node, spec) in graph.imported_modules() {
            if package_name_matches(spec, &demand.lockfile_packages) {
                frontier.push(node.clone());
            }
        }
    }

    let mut visited = FxHashSet::default();
    let mut reachable = PathSet::default();
    expand_reverse_reachable(graph, frontier, &mut visited, &mut reachable);

    let known_files: FxHashSet<&Path> = all_files.iter().map(PathBuf::as_path).collect();
    let mut processed = PathSet::default();
    let mut endpoints: FxHashMap<PathBuf, NodeId> = fx_map();
    let mut new_edges: Vec<Edge> = Vec::new();
    let mut all_reachable_files: Vec<PathBuf> = Vec::new();

    loop {
        let new_targets: Vec<PathBuf> = reachable
            .iter()
            .filter(|path| {
                known_files.contains(path.as_path()) && processed.insert((*path).clone())
            })
            .cloned()
            .collect();
        if new_targets.is_empty() {
            break;
        }
        all_reachable_files.extend(new_targets.iter().cloned());
        if deferred.is_empty() {
            break;
        }
        let (suffix_index, dir_index) = build_fixture_indexes(root, &new_targets);
        let target_set: FxHashMap<&Path, ()> =
            new_targets.iter().map(|p| (p.as_path(), ())).collect();
        let mut next_frontier = Vec::new();
        for (file, owner, refs) in &deferred.readers {
            let mut computed = FxHashSet::default();
            let mut confirmed = FxHashSet::default();
            for spec in refs {
                let (spec, targets) = match spec.strip_prefix("computed:") {
                    Some(prefix) => (prefix, &mut computed),
                    None => (spec.as_str(), &mut confirmed),
                };
                for target in
                    resolve_fixture_spec(file, owner, spec, &suffix_index, &dir_index, &target_set)
                {
                    targets.insert(*target);
                }
            }
            if computed.is_empty() && confirmed.is_empty() {
                continue;
            }
            let reader = intern_file(interner, file);
            for &target in computed.union(&confirmed) {
                let endpoint = endpoints
                    .entry(target.to_path_buf())
                    .or_insert_with(|| intern_file(interner, target));
                new_edges.push((reader.clone(), endpoint.clone(), EdgeKind::Resource));
            }
            for target in computed.difference(&confirmed) {
                graph
                    .rust_test_facts
                    .computed_fixture_readers
                    .entry((*target).to_path_buf())
                    .or_default()
                    .insert(file.clone());
            }
            if !reachable.contains(file.as_path()) {
                next_frontier.push(reader);
            }
        }
        if next_frontier.is_empty() {
            break;
        }
        expand_reverse_reachable(graph, next_frontier, &mut visited, &mut reachable);
    }

    if has_build_readers && !all_reachable_files.is_empty() {
        let (suffix_index, dir_index) = build_fixture_indexes(root, &all_reachable_files);
        let target_set: FxHashMap<&Path, ()> = all_reachable_files
            .iter()
            .map(|p| (p.as_path(), ()))
            .collect();
        graph
            .rust_test_facts
            .compiled
            .record_build_resources(|file, owner, spec| {
                resolve_fixture_spec(file, owner, spec, &suffix_index, &dir_index, &target_set)
            });
    }

    if !new_edges.is_empty() {
        graph.append_canonical_edges(new_edges);
    }
}
