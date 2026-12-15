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
    all_forward: &FxHashMap<PathBuf, Vec<PathBuf>>,
    all_reverse: &FxHashMap<PathBuf, Vec<PathBuf>>,
) -> FxHashSet<PathBuf> {
    let mut test_seeds = Vec::new();
    let mut non_test_roots = Vec::new();
    for file in facts.graph_file_universe() {
        let path = file.to_path_buf();
        if test_filter.is_match(root, file) {
            test_seeds.push(path);
        } else if all_reverse.get(file).is_none_or(Vec::is_empty) {
            non_test_roots.push(path);
        }
    }
    let test_reachable = forward_reachable(test_seeds, all_forward);
    let non_test_reachable = forward_reachable(non_test_roots, all_forward);
    let mut test_only = FxHashSet::default();
    for file in facts.graph_file_universe() {
        let path = file.to_path_buf();
        if test_filter.is_match(root, file)
            || (test_reachable.contains(&path) && !non_test_reachable.contains(&path))
        {
            test_only.insert(path);
        }
    }
    test_only
}

fn forward_reachable(
    seeds: Vec<PathBuf>,
    forward: &FxHashMap<PathBuf, Vec<PathBuf>>,
) -> FxHashSet<PathBuf> {
    let mut visited = FxHashSet::default();
    let mut queue: VecDeque<PathBuf> = VecDeque::new();
    for seed in seeds {
        if visited.insert(seed.clone()) {
            queue.push_back(seed);
        }
    }
    while let Some(node) = queue.pop_front() {
        if let Some(children) = forward.get(&node) {
            for child in children {
                if visited.insert(child.clone()) {
                    queue.push_back(child.clone());
                }
            }
        }
    }
    visited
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

pub(super) fn record_all_graph_edges(
    file: &Path,
    graph: &DepGraph,
    facts: &CheckFactMap,
    all_forward: &mut FxHashMap<PathBuf, Vec<PathBuf>>,
    all_reverse: &mut FxHashMap<PathBuf, Vec<PathBuf>>,
) {
    let Some(ts) = usable_ts(facts, file) else {
        return;
    };
    for imp in &ts.imports {
        if imp.computed
            || !matches!(
                imp.kind,
                ImportKind::Static | ImportKind::Dynamic | ImportKind::Require
            )
        {
            continue;
        }
        if let Some(target) = graph.resolved_import_file_for_kind(file, &imp.specifier, imp.kind) {
            let target = target.to_path_buf();
            all_forward
                .entry(file.to_path_buf())
                .or_default()
                .push(target.clone());
            all_reverse
                .entry(target)
                .or_default()
                .push(file.to_path_buf());
        }
    }
}
