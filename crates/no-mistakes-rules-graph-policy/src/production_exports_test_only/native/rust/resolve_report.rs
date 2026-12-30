use super::parse::{RustPathRef, RustVisibility};
use super::resolve_index::{DeclKey, ModIndex, ModKey};
use super::resolve_modules::module_bindings;
use super::resolve_paths::{follow_reexports_all, resolve_item_path_all};
use super::resolve_reexports::descend_modules;
use super::resolve_scope::FileScopes;
use crate::production_exports_test_only::native::NativeContext;
use no_mistakes_core::codebase::dependencies::graph::rust_test_facts::OrdinaryWorkspace;
use std::collections::{BTreeSet, HashSet};
use std::path::{Path, PathBuf};

pub(super) struct Consumed<'a> {
    pub(super) uncertain: &'a HashSet<DeclKey>,
    pub(super) platform: &'a HashSet<DeclKey>,
    pub(super) prod: &'a HashSet<DeclKey>,
    pub(super) test: &'a HashSet<DeclKey>,
    pub(super) same_file: &'a HashSet<DeclKey>,
}

/// Test-only exports. A file compiled by several Cargo targets holds one declaration per target:
/// it counts as used when any of them is, and is reported once.
pub(super) fn findings(
    ctx: &NativeContext<'_>,
    ws: &OrdinaryWorkspace,
    idx: &ModIndex,
    consumed: &Consumed<'_>,
) -> Vec<(PathBuf, usize, String)> {
    let mut used: HashSet<(&Path, usize, &str)> = HashSet::new();
    for (key, (file, decl)) in &idx.decls {
        if consumed.uncertain.contains(key)
            || consumed.platform.contains(key)
            || (ctx.options.ignore_exports_used_in_file && consumed.same_file.contains(key))
            || consumed.prod.contains(key)
            || is_affected_by_broken_crate(key, &decl.vis, ws, &idx.broken_crates)
        {
            used.insert((file, decl.line, &decl.name));
        }
    }
    let mut reported = HashSet::new();
    let mut out = Vec::new();
    for (key, (file, decl)) in &idx.decls {
        if ctx.options.production(file)
            && ctx.filter.is_match(file)
            && consumed.test.contains(key)
            && !used.contains(&(file.as_path(), decl.line, decl.name.as_str()))
            && reported.insert((file, decl.line, &decl.name))
        {
            out.push((file.clone(), decl.line, decl.name.clone()));
        }
    }
    out
}

pub(super) fn resolve_qualified_ref(
    cur: &ModKey,
    pref: &RustPathRef,
    scopes: &FileScopes,
    is_test: bool,
    ws: &OrdinaryWorkspace,
    idx: &ModIndex,
    ambiguous: &mut Option<usize>,
) -> Vec<DeclKey> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    if let Some(first) = pref.segments.first() {
        let (targets, blocked) = module_bindings(scopes, pref, first, is_test, cur, idx, ambiguous);
        let rest = &pref.segments[1..];
        for aliased in &targets {
            for split in [rest.len(), rest.len().saturating_sub(1)] {
                if split == 0 {
                    continue;
                }
                let mut target = aliased.clone();
                target.mod_path.extend(rest[..split - 1].iter().cloned());
                for (module, _) in descend_modules(target, idx) {
                    let key = DeclKey {
                        module,
                        name: rest[split - 1].clone(),
                    };
                    for (found, _) in follow_reexports_all(key, idx) {
                        if seen.insert(found.clone()) {
                            out.push(found);
                        }
                    }
                }
            }
        }
        if blocked {
            return out;
        }
    }
    let mut expanded = pref.segments.clone();
    for len in [expanded.len(), expanded.len().saturating_sub(1)] {
        if len < 2 {
            continue;
        }
        expanded.truncate(len);
        for (found, _) in resolve_item_path_all(cur, &expanded, ws, idx) {
            if seen.insert(found.clone()) {
                out.push(found);
            }
        }
        if !out.is_empty() {
            return out;
        }
    }
    out
}

fn is_affected_by_broken_crate(
    key: &DeclKey,
    vis: &RustVisibility,
    ws: &OrdinaryWorkspace,
    broken: &BTreeSet<PathBuf>,
) -> bool {
    broken.contains(&key.module.crate_dir)
        || (matches!(vis, RustVisibility::Public)
            && broken.iter().any(|b| {
                ws.packages
                    .get(b)
                    .is_some_and(|pkg| pkg.dep_packages.contains(&key.module.crate_dir))
            }))
}

#[cfg(test)]
mod tests;
