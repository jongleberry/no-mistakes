use super::super::super::syntax::{Parsed, ScopedPath, Visible};
use super::super::super::OrdinaryWorkspace;
use super::super::names::Names;
use super::{Found, Kind, Targets, Trace};
use crate::codebase::lang_frontends::RustMembers;
use crate::fx::{fx_map, FxHashMap};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

/// Maps `(owner_package_dir, type_name, member_name)` to files whose inherent
/// `impl` declares that public member.
pub(super) type ImplIndex<'a> = FxHashMap<(Option<&'a Path>, &'a str, &'a str), Vec<&'a Path>>;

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

pub(super) fn build_impl_index<'a>(
    workspace: &'a OrdinaryWorkspace,
    rust_members: &'a BTreeMap<PathBuf, RustMembers>,
) -> ImplIndex<'a> {
    let mut index: ImplIndex<'a> = fx_map();
    for (file, members) in rust_members {
        let pkg = workspace.owner_dir(file);
        for (member, owner) in &members.impl_members {
            index
                .entry((pkg, owner.as_str(), member.as_str()))
                .or_default()
                .push(file.as_path());
        }
    }
    index
}

pub(super) fn collect_assoc_member<'a>(
    trace: &mut Trace<'_, 'a>,
    type_file: &'a Path,
    type_name: &'a str,
    member_name: &str,
) {
    let pkg = trace.names.workspace.owner_dir(type_file);
    let Some(impl_files) = trace
        .impl_index
        .and_then(|idx| idx.get(&(pkg, type_name, member_name)))
    else {
        return;
    };
    for &impl_file in impl_files {
        trace.files.push(impl_file);
        trace.hops.push((impl_file, member_name.to_owned()));
    }
}

pub(super) fn file_targets<'a>(
    names: &Names<'a>,
    impl_index: &ImplIndex<'a>,
    rust_members: &BTreeMap<PathBuf, RustMembers>,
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
            if let [Found::Item(target, name)] = found.as_slice() {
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
    let pure = pure_reexports(
        names,
        impl_index,
        file,
        parsed,
        mounts,
        &direct_used,
        rust_members,
    );
    let targets: BTreeSet<_> = trace.files.into_iter().filter(|f| *f != file).collect();
    Targets {
        mounted: true,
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
    rust_members: &BTreeMap<PathBuf, RustMembers>,
) -> Vec<(PathBuf, String, String)> {
    let opaque = rust_members.get(file);
    let mut out: BTreeSet<(PathBuf, String, String)> = BTreeSet::new();
    for binding in &parsed.bindings {
        if matches!(binding.visible, Visible::Up(0)) {
            continue;
        }
        let key = (binding.path.scope.clone(), binding.name.clone());
        if parsed.used_bindings.contains(&key)
            || opaque.is_some_and(|m| m.has_opaque_ref(&binding.name))
        {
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
            if let [Found::Item(target, orig)] = found.as_slice() {
                if *target != file && !direct_used.contains(&(*target, (*orig).to_owned())) {
                    out.insert((
                        (*target).to_owned(),
                        (*orig).to_owned(),
                        binding.name.clone(),
                    ));
                }
            }
            for (hop_file, hop_name) in trace.hops.drain(..) {
                if hop_file != file && !direct_used.contains(&(hop_file, hop_name.clone())) {
                    out.insert((hop_file.to_owned(), hop_name, binding.name.clone()));
                }
            }
            trace.files.clear();
        }
    }
    out.into_iter().collect()
}
