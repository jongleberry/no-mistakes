use super::super::modules::Modules;
use super::super::{Edge, EdgeKind, NodeId, PathInterner, RustTestFacts};
use crate::fx::{fx_map, FxHashMap, PathSet};
use index::{build_fixture_indexes, resolve_fixture_spec};
use std::path::{Path, PathBuf};

pub(crate) mod demand;
mod index;
mod reachability;

pub(super) fn emit_special_rust_edges(
    facts: &mut RustTestFacts,
    modules: &Modules<'_>,
    inventory: super::FixtureInventory<'_>,
    edges: &mut Vec<Edge>,
    interner: &PathInterner,
    defer_fixtures: bool,
) -> FxHashMap<PathBuf, PathSet> {
    let harness_containers = &facts.harness_containers;
    for (parent, child) in modules.test_only_attachments() {
        // It replaces a module of the product. Only the names it uses link it.
        if facts.stands_in(child) && facts.runs_no_test(child) {
            continue;
        }
        edges.push((
            NodeId::file_in(interner, child),
            NodeId::file_in(interner, parent),
            EdgeKind::RustUse,
        ));
    }
    for (includer, included) in modules.includes() {
        if !harness_containers.contains(includer.file) && !harness_containers.contains(*included) {
            edges.push((
                NodeId::file_in(interner, includer.file),
                NodeId::file_in(interner, included),
                EdgeKind::RustUse,
            ));
        }
        edges.push((
            NodeId::file_in(interner, included),
            NodeId::file_in(interner, includer.file),
            EdgeKind::RustUse,
        ));
    }

    let (root, files) = (inventory.root, inventory.files);
    let ordinary = modules
        .inventory
        .iter()
        .map(|(&file, &(owner, parsed))| (file, owner, &parsed.fixture_refs));
    // Fragment strings are always repo-relative, so they need no manifest base.
    let literals = inventory
        .fragments
        .iter()
        .map(|(file, refs)| (file.as_path(), root, refs));
    let mut readers = ordinary
        .chain(literals)
        .filter(|(_, _, refs)| !refs.is_empty())
        .peekable();
    let mut possible: FxHashMap<PathBuf, PathSet> = fx_map();
    if readers.peek().is_none() && !facts.compiled.has_build_readers() {
        return possible;
    }
    if defer_fixtures {
        facts.deferred_fixture_readers = Some(demand::DeferredFixtureReaders::from_iter(
            readers.map(|(file, owner, refs)| (file, owner, refs.as_slice())),
        ));
        return possible;
    }
    let (suffix_index, dir_index) = build_fixture_indexes(root, files, inventory.links);
    let all_file_set: FxHashMap<&Path, ()> = files.iter().map(|p| (p.as_path(), ())).collect();
    let mut endpoints = fx_map();
    for (file, owner, refs) in readers {
        let mut computed = crate::fx::FxHashSet::default();
        let mut confirmed = crate::fx::FxHashSet::default();
        for spec in refs {
            let (spec, targets) = match spec.strip_prefix("computed:") {
                Some(prefix) => (prefix, &mut computed),
                None => (spec.as_str(), &mut confirmed),
            };
            for target in
                resolve_fixture_spec(file, owner, spec, &suffix_index, &dir_index, &all_file_set)
            {
                targets.insert(*target);
            }
        }
        let reader = intern_file(interner, file);
        for &target in computed.union(&confirmed) {
            let endpoint = endpoints
                .entry(target)
                .or_insert_with(|| intern_file(interner, target));
            edges.push((reader.clone(), endpoint.clone(), EdgeKind::Resource));
        }
        // Only an exact edge from this same reader supersedes its prefix.
        for target in computed.difference(&confirmed) {
            possible
                .entry((*target).to_path_buf())
                .or_default()
                .insert(file.to_path_buf());
        }
    }
    facts.compiled.record_build_resources(|file, owner, spec| {
        resolve_fixture_spec(file, owner, spec, &suffix_index, &dir_index, &all_file_set)
            .iter()
            .copied()
    });
    possible
}

fn intern_file(interner: &PathInterner, path: &Path) -> NodeId {
    if let Some(observer) = crate::diagnostics::current() {
        observer.increment("rust.fixture_file_interns", 1);
    }
    NodeId::file_in(interner, path)
}
#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod tests;
