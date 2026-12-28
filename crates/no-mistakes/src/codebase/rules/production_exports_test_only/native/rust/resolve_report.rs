use super::resolve_index::{DeclKey, ModIndex};
use super::resolve_paths::is_affected_by_broken_crate;
use crate::codebase::dependencies::graph::rust_test_facts::OrdinaryWorkspace;
use crate::codebase::rules::production_exports_test_only::native::NativeContext;
use std::collections::HashSet;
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
