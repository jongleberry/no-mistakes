use super::super::modules::Modules;
use super::super::{Edge, EdgeKind, NodeId, PathInterner, RustTestFacts};
use crate::codebase::ts_resolver::normalize_path;
use crate::fx::{fx_map, FxHashMap, PathSet};
use std::path::{Path, PathBuf};

pub(super) fn record_file_flags(facts: &mut RustTestFacts, modules: &Modules<'_>) {
    for (&file, (_, parsed)) in &modules.inventory {
        if parsed.has_macro_def {
            facts.macro_def_files.insert(file.to_path_buf());
        }
        if parsed.has_macro_export {
            facts.macro_export_files.insert(file.to_path_buf());
        }
        if parsed.unjudgeable_include {
            facts.unjudgeable_include_files.insert(file.to_path_buf());
        }
        if parsed.unjudgeable_test_macro {
            facts
                .unjudgeable_test_macro_files
                .insert(file.to_path_buf());
        }
    }
}

pub(super) fn emit_special_rust_edges(
    harness_containers: &PathSet,
    modules: &Modules<'_>,
    inventory: (&Path, &[PathBuf]),
    edges: &mut Vec<Edge>,
    interner: &PathInterner,
) -> FxHashMap<PathBuf, PathSet> {
    for (parent, child) in modules.test_only_attachments() {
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
    emit_fixture_edges(modules, inventory, edges, interner)
}

fn emit_fixture_edges(
    modules: &Modules<'_>,
    (root, all_files): (&Path, &[PathBuf]),
    edges: &mut Vec<Edge>,
    interner: &PathInterner,
) -> FxHashMap<PathBuf, PathSet> {
    let mut possible: FxHashMap<PathBuf, PathSet> = fx_map();
    if !modules
        .inventory
        .values()
        .any(|(_, parsed)| !parsed.fixture_refs.is_empty())
    {
        return possible;
    }
    let (suffix_index, dir_index) = build_fixture_indexes(root, all_files);
    let all_file_set: FxHashMap<&Path, ()> = all_files.iter().map(|p| (p.as_path(), ())).collect();
    for (&file, (owner, parsed)) in &modules.inventory {
        let mut computed = PathSet::default();
        let mut confirmed = PathSet::default();
        for spec in &parsed.fixture_refs {
            let (spec, targets) = match spec.strip_prefix("computed:") {
                Some(prefix) => (prefix, &mut computed),
                None => (spec.as_str(), &mut confirmed),
            };
            for target in
                resolve_fixture_spec(file, owner, spec, &suffix_index, &dir_index, &all_file_set)
            {
                edges.push((
                    NodeId::file_in(interner, file),
                    NodeId::file_in(interner, &target),
                    EdgeKind::Resource,
                ));
                targets.insert(target);
            }
        }
        // Only an exact edge from this same reader supersedes its prefix.
        for target in computed.difference(&confirmed) {
            possible
                .entry(target.clone())
                .or_default()
                .insert(file.to_path_buf());
        }
    }
    possible
}

fn build_fixture_indexes(
    root: &Path,
    all_files: &[PathBuf],
) -> (
    FxHashMap<String, Vec<PathBuf>>,
    FxHashMap<PathBuf, Vec<PathBuf>>,
) {
    let mut suffix_index: FxHashMap<String, Vec<PathBuf>> = fx_map();
    let mut dir_index: FxHashMap<PathBuf, Vec<PathBuf>> = fx_map();
    for file in all_files {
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
            suffix_index
                .entry(rel.to_string())
                .or_default()
                .push(file.clone());
            let mut cur_rel = rel;
            while let Some((dir_rel, _)) = cur_rel.rsplit_once('/') {
                suffix_index
                    .entry(dir_rel.to_string())
                    .or_default()
                    .push(file.clone());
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
                .push(file.clone());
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

fn resolve_fixture_spec(
    file: &Path,
    owner: &Path,
    spec: &str,
    suffix_index: &FxHashMap<String, Vec<PathBuf>>,
    dir_index: &FxHashMap<PathBuf, Vec<PathBuf>>,
    all_file_set: &FxHashMap<&Path, ()>,
) -> Vec<PathBuf> {
    if let Some(repo_rel) = spec.strip_prefix("repo:") {
        let trimmed = repo_rel.trim_end_matches('/');
        return suffix_index.get(trimmed).cloned().unwrap_or_default();
    }
    let (base, rel) = if let Some(r) = spec.strip_prefix("manifest:") {
        (owner, r)
    } else if let Some(r) = spec.strip_prefix("file:") {
        (file.parent().unwrap_or(file), r)
    } else {
        return Vec::new();
    };
    let abs = normalize_path(&base.join(rel));
    if all_file_set.contains_key(abs.as_path()) {
        return vec![abs];
    }
    if let Some(dir_hits) = dir_index.get(&abs) {
        return dir_hits.clone();
    }
    let slash = no_mistakes_invocation::RepoPath::slash_portable_display(&abs);
    for sfx in extract_fixture_suffixes(&slash).into_iter().rev() {
        if sfx.split('/').count() >= 2 {
            if let Some(hits) = suffix_index.get(sfx) {
                return hits.clone();
            }
        }
    }
    Vec::new()
}
