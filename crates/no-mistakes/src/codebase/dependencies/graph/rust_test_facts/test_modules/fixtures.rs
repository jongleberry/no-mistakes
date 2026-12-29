use super::super::modules::Modules;
use super::super::{Edge, EdgeKind, NodeId, PathInterner, RustTestFacts};
use super::compiled::fixture_path;
use crate::fx::{fx_map, FxHashMap, PathSet};
use std::path::{Path, PathBuf};

pub(crate) mod demand;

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
    let (suffix_index, dir_index) = build_fixture_indexes(root, files);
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
    });
    possible
}

type SuffixIndex<'a> = FxHashMap<String, Vec<&'a Path>>;
type DirectoryIndex<'a> = FxHashMap<PathBuf, Vec<&'a Path>>;

fn build_fixture_indexes<'a>(
    root: &Path,
    files: &'a [PathBuf],
) -> (SuffixIndex<'a>, DirectoryIndex<'a>) {
    let mut suffix_index: SuffixIndex<'a> = fx_map();
    let mut dir_index: DirectoryIndex<'a> = fx_map();
    for file in files {
        // Checkout ancestors are outside the analyzed inventory.
        let Ok(relative) = file.strip_prefix(root) else {
            continue;
        };
        let slash = no_mistakes_invocation::RepoPath::slash_portable_display(relative);
        let suffixes = extract_fixture_suffixes(&slash);
        let Some(&outermost) = suffixes.first() else {
            continue;
        };
        for rel in suffixes {
            suffix_index.entry(rel.to_string()).or_default().push(file);
            let mut cur_rel = rel;
            while let Some((dir_rel, _)) = cur_rel.rsplit_once('/') {
                suffix_index
                    .entry(dir_rel.to_string())
                    .or_default()
                    .push(file);
                cur_rel = dir_rel;
            }
        }
        // A nested fixture root still belongs to every enclosing directory.
        let mut cur_rel = outermost;
        let mut cur_abs = file.parent();
        while let Some(((dir_rel, _), abs_dir)) = cur_rel.rsplit_once('/').zip(cur_abs) {
            dir_index
                .entry(abs_dir.to_path_buf())
                .or_default()
                .push(file);
            cur_abs = abs_dir.parent();
            cur_rel = dir_rel;
        }
    }
    (suffix_index, dir_index)
}

fn extract_fixture_suffixes(slash: &str) -> Vec<&str> {
    let mut hits: Vec<(usize, &str)> = Vec::new();
    for marker in ["test-cases/", "fixtures/"] {
        for (pos, _) in slash.match_indices(marker) {
            if pos == 0 || slash.as_bytes()[pos - 1] == b'/' {
                hits.push((pos, &slash[pos..]));
            }
        }
    }
    hits.sort_unstable_by_key(|(pos, _)| *pos);
    hits.into_iter().map(|(_, s)| s).collect()
}

fn resolve_fixture_spec<'a>(
    file: &Path,
    owner: &Path,
    spec: &str,
    suffix_index: &'a SuffixIndex<'a>,
    dir_index: &'a DirectoryIndex<'a>,
    all_file_set: &'a FxHashMap<&'a Path, ()>,
) -> &'a [&'a Path] {
    if let Some(repo_rel) = spec.strip_prefix("repo:") {
        let trimmed = repo_rel.trim_end_matches('/');
        return suffix_index
            .get(trimmed)
            .map(Vec::as_slice)
            .unwrap_or_default();
    }
    let Some(abs) = fixture_path(file, owner, spec) else {
        return &[];
    };
    if let Some((path, _)) = all_file_set.get_key_value(abs.as_path()) {
        return std::slice::from_ref(path);
    }
    if let Some(dir_hits) = dir_index.get(&abs) {
        return dir_hits;
    }
    let slash = no_mistakes_invocation::RepoPath::slash_portable_display(&abs);
    for sfx in extract_fixture_suffixes(&slash).into_iter().rev() {
        if sfx.split('/').count() >= 2 {
            if let Some(hits) = suffix_index.get(sfx) {
                return hits;
            }
        }
    }
    &[]
}

fn intern_file(interner: &PathInterner, path: &Path) -> NodeId {
    if let Some(observer) = crate::diagnostics::current() {
        observer.increment("rust.fixture_file_interns", 1);
    }
    NodeId::file_in(interner, path)
}
#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod tests;
