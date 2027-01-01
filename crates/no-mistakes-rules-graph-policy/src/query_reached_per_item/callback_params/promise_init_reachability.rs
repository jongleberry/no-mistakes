use super::super::super::{CheckFactMap, DepGraph};
use super::super::usable_ts;
use no_mistakes_core::codebase::dependencies::extract::ImportKind;
use no_mistakes_core::codebase::test_filter::TestFileFilter;
use no_mistakes_core::fx::{FxHashMap, FxHashSet};
use std::collections::{BTreeSet, VecDeque};
use std::path::{Path, PathBuf};

pub(super) fn collect_test_only_modules(
    root: &Path,
    test_filter: &TestFileFilter,
    facts: &CheckFactMap,
    graph: &DepGraph,
    session: Option<&super::AnalysisSession>,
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
    if let Some(session) = session {
        seed_bins(root, session, &files, &tests, &mut roots);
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
        .filter_map(move |imp| {
            graph.resolved_runtime_import_file_for_kind(file, &imp.specifier, imp.kind)
        })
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

fn seed_bins<'a>(
    root: &Path,
    session: &super::AnalysisSession,
    files: &FxHashSet<&'a Path>,
    tests: &FxHashSet<&Path>,
    roots: &mut FxHashSet<&'a Path>,
) {
    let visible = session.visible_paths(root);
    let sources = visible.source_store_for(root);
    for path in visible
        .paths_for(root)
        .iter()
        .filter(|p| p.ends_with("package.json"))
    {
        let Ok(manifest) = sources.parse_json_path(path) else {
            continue;
        };
        let Some(bin) = manifest.get("bin") else {
            continue;
        };
        let entries = bin.as_str().into_iter().chain(
            bin.as_object()
                .into_iter()
                .flat_map(|map| map.values())
                .filter_map(|v| v.as_str()),
        );
        for name in entries {
            let entry =
                no_mistakes_core::codebase::ts_resolver::normalize_path(&path.with_file_name(name));
            if let Some(&file) = files.get(entry.as_path()) {
                if !tests.contains(file) {
                    roots.insert(file);
                }
            }
        }
    }
}
