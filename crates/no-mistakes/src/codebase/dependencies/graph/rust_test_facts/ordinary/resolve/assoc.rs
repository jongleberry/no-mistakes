use super::super::super::syntax::{Parsed, ScopedPath, Visible};
use super::super::names::Names;
use super::impl_index::ImplIndex;
use super::{Found, Kind, Targets, Trace};
use crate::codebase::lang_frontends::LangFactMap;
use crate::fx::FxHashMap;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

pub(super) fn truncate_trace(trace: &mut Trace<'_, '_>, files_len: usize, hops_len: usize) {
    trace.files.truncate(files_len);
    trace.hops.truncate(hops_len);
}

pub(super) fn is_open_path(trace: &Trace<'_, '_>, path: &ScopedPath) -> bool {
    trace.open.iter().any(|open| std::ptr::eq(*open, path))
}

pub(super) fn follow_path<'a>(
    trace: &mut Trace<'_, 'a>,
    node: usize,
    file: &'a Path,
    path: &'a ScopedPath,
    kind: Kind,
) -> Vec<Found<'a>> {
    trace.open.push(path);
    let found = trace.resolve(node, file, path, kind).unwrap_or_default();
    trace.open.pop();
    found
}

pub(super) fn import_path<'a>(
    trace: &mut Trace<'_, 'a>,
    node: usize,
    file: &'a Path,
    path: &'a ScopedPath,
    kind: Kind,
) -> Option<Vec<Found<'a>>> {
    let (start, start_hops) = (trace.files.len(), trace.hops.len());
    trace.files.push(file);
    let found = follow_path(trace, node, file, path, kind);
    if found.is_empty() && kind != Kind::Any {
        let (hops, hops_len) = (trace.files.len(), trace.hops.len());
        let other = follow_path(trace, node, file, path, Kind::Any);
        if other.is_empty() {
            truncate_trace(trace, hops, hops_len);
            return Some(found);
        }
        truncate_trace(trace, start, start_hops);
        return None;
    }
    Some(found)
}

pub(super) fn collect_assoc_member<'a>(
    trace: &mut Trace<'_, 'a>,
    owner: usize,
    type_name: &'a str,
    member_name: &str,
) {
    let Some(index) = trace.impl_index else {
        return;
    };
    index.collect((owner, type_name), member_name, trace);
}

pub(super) fn file_targets<'a>(
    names: &Names<'a>,
    impl_index: &ImplIndex<'a>,
    facts: &LangFactMap,
    file: &'a Path,
    parsed: &'a Parsed,
) -> Targets {
    let Some(mounts) = names.mounts.get(file) else {
        return Targets::default();
    };
    let mut trace = Trace::with_impls(names, impl_index);
    let mut items: BTreeSet<(&'a Path, String)> = BTreeSet::new();
    let mut direct_used: BTreeSet<(&'a Path, String)> = BTreeSet::new();
    let tests = parsed.inline.iter().flat_map(|inline| &inline.paths);
    for path in parsed.paths.iter().chain(tests).chain(&parsed.singles) {
        let is_use = path.import == Some(true);
        for &node in mounts.get(&path.scope).into_iter().flatten() {
            let mut found = trace.use_path(node, file, path);
            found.dedup();
            if let [Found::Item(target, name, _)] = found.as_slice() {
                if *target != file {
                    let entry = (*target, (*name).to_owned());
                    if !is_use {
                        direct_used.insert(entry.clone());
                    }
                    items.insert(entry);
                }
            }
            for (hop_file, hop_name) in trace.hops.drain(..) {
                if hop_file != file {
                    let entry = (hop_file, hop_name);
                    if !is_use {
                        direct_used.insert(entry.clone());
                    }
                    items.insert(entry);
                }
            }
        }
    }
    let pure = pure_reexports(names, impl_index, file, parsed, mounts, &direct_used, facts);
    let targets: BTreeSet<_> = trace.files.into_iter().filter(|f| *f != file).collect();
    Targets {
        mounted: true,
        origins: if facts.rust_origins {
            super::origins::collect(names, file, parsed, facts)
        } else {
            Default::default()
        },
        uncertain: trace
            .uncertain
            .into_iter()
            .filter(|(f, _)| f != file)
            .collect(),
        files: targets.into_iter().map(Path::to_owned).collect(),
        items: items.into_iter().map(|(p, n)| (p.to_owned(), n)).collect(),
        pure_reexports: pure,
    }
}

fn pure_reexports<'a>(
    names: &Names<'a>,
    impl_index: &ImplIndex<'a>,
    file: &'a Path,
    parsed: &'a Parsed,
    mounts: &FxHashMap<Vec<String>, Vec<usize>>,
    direct_used: &BTreeSet<(&'a Path, String)>,
    facts: &LangFactMap,
) -> Vec<(PathBuf, String, String)> {
    let opaque = facts.rust_members.get(file);
    let captures = facts.files.get(file).map(|f| &f.capture_lines);
    let mut used_targets: BTreeSet<(PathBuf, String)> = BTreeSet::new();
    let mut out: BTreeSet<(PathBuf, String, String)> = BTreeSet::new();
    for binding in &parsed.bindings {
        let key = (binding.path.scope.clone(), binding.name.clone());
        let is_used = parsed.used_bindings.contains(&key)
            || opaque.is_some_and(|m| m.has_opaque_ref(&binding.name))
            || captures.is_some_and(|c| c.contains_key(&binding.name));
        let pattern = parsed.patterns.contains(&key);
        if !is_used && !pattern && matches!(binding.visible, Visible::Up(0)) {
            continue;
        }
        let Some(nodes) = mounts.get(&binding.path.scope) else {
            continue;
        };
        let mut trace = Trace::with_impls(names, impl_index);
        for &node in nodes {
            let mut found = trace
                .resolve(node, file, &binding.path, Kind::Any)
                .unwrap_or_default();
            found.dedup();
            // A local binding can shadow a function of the same name.
            let pattern_use = pattern
                && !matches!(found.as_slice(),
                [Found::Item(owner, name, _)] if facts.files.get(*owner).is_some_and(|source| {
                    let mut kinds = source.declarations.iter().zip(&source.declaration_kinds)
                        .filter_map(|(decl, kind)| (decl == *name).then_some(*kind));
                    kinds.clone().any(|kind| kind == "function") && !kinds.any(|kind| kind == "const")
                }));
            let mut record = |target: &'a Path, orig: String| {
                if target == file {
                    return;
                }
                if is_used || pattern_use {
                    used_targets.insert((target.to_owned(), orig));
                } else if !matches!(binding.visible, Visible::Up(0))
                    && !direct_used.contains(&(target, orig.clone()))
                {
                    out.insert((target.to_owned(), orig, binding.name.clone()));
                }
            };
            if let [Found::Item(target, orig, _)] = found.as_slice() {
                record(target, (*orig).to_owned());
            }
            for (hop_file, hop_name) in trace.hops.drain(..) {
                record(hop_file, hop_name);
            }
            trace.files.clear();
        }
    }
    out.retain(|(target, orig, _)| !used_targets.contains(&(target.clone(), orig.clone())));
    out.into_iter().collect()
}
