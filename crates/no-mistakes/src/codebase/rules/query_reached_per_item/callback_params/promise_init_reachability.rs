use super::super::super::{CheckFactMap, DepGraph};
use super::super::usable_ts;
use crate::codebase::dependencies::extract::ImportKind;
use crate::codebase::test_filter::TestFileFilter;
use crate::fx::{FxHashMap, FxHashSet};
use std::collections::{BTreeSet, VecDeque};
use std::path::{Path, PathBuf};

pub(super) fn collect_test_only_modules(
    root: &Path,
    test_filter: &TestFileFilter,
    facts: &CheckFactMap,
    graph: &DepGraph,
) -> FxHashSet<PathBuf> {
    // Supplemental facts can resolve imports outside the graph universe.
    // Only files in the universe can seed or extend either traversal.
    let files: FxHashSet<_> = facts
        .graph_file_universe()
        .iter()
        .map(PathBuf::as_path)
        .collect();
    let tests: FxHashSet<_> = files
        .iter()
        .copied()
        .filter(|file| test_filter.is_match(root, file))
        .collect();
    let mut roots: FxHashSet<_> = files.difference(&tests).copied().collect();
    for &file in &files {
        for target in imports(file, graph, facts) {
            roots.remove(target);
        }
    }
    let mut test_only = forward_reachable(&tests, &files, graph, facts);
    let production = forward_reachable(&roots, &files, graph, facts);
    test_only.retain(|file| tests.contains(file) || !production.contains(file));
    test_only.into_iter().map(Path::to_path_buf).collect()
}

fn forward_reachable<'a>(
    seeds: &FxHashSet<&'a Path>,
    files: &FxHashSet<&Path>,
    graph: &'a DepGraph,
    facts: &'a CheckFactMap,
) -> FxHashSet<&'a Path> {
    let mut visited = seeds.clone();
    let mut queue: VecDeque<_> = seeds.iter().copied().collect();
    while let Some(node) = queue.pop_front() {
        for child in imports(node, graph, facts) {
            if files.contains(child) && visited.insert(child) {
                queue.push_back(child);
            }
        }
    }
    visited
}

fn imports<'a>(
    file: &'a Path,
    graph: &'a DepGraph,
    facts: &'a CheckFactMap,
) -> impl Iterator<Item = &'a Path> {
    usable_ts(facts, file)
        .into_iter()
        .flat_map(|ts| &ts.imports)
        .filter(|imp| {
            !imp.computed
                && matches!(
                    imp.kind,
                    ImportKind::Static | ImportKind::Dynamic | ImportKind::Require
                )
        })
        .filter_map(move |imp| graph.resolved_import_file_for_kind(file, &imp.specifier, imp.kind))
}

pub(super) fn collect_ancestors(
    writers: &FxHashSet<PathBuf>,
    reverse: &FxHashMap<PathBuf, Vec<PathBuf>>,
) -> BTreeSet<PathBuf> {
    let mut ancestors = BTreeSet::new();
    let mut queue: VecDeque<PathBuf> = writers.iter().cloned().collect();
    for writer in writers {
        ancestors.insert(writer.clone());
    }
    while let Some(node) = queue.pop_front() {
        if let Some(parents) = reverse.get(&node) {
            for parent in parents {
                if ancestors.insert(parent.clone()) {
                    queue.push_back(parent.clone());
                }
            }
        }
    }
    ancestors
}
