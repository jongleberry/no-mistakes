use super::parse::{ParsedRustFile, RustUse};
use super::resolve_index::{DeclKey, ModIndex, ModKey};
use super::resolve_paths::{extend_mod, follow_all_visited, is_local_or_ws_path, module_candidate, resolve_mod_path};
use crate::codebase::dependencies::graph::rust_test_facts::OrdinaryWorkspace;
use crate::codebase::rules::production_exports_test_only::native::NativeContext;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};

pub(super) fn index_reexports(
    ctx: &NativeContext<'_>,
    ws: &OrdinaryWorkspace,
    parsed: &BTreeMap<PathBuf, ParsedRustFile>,
    idx: &mut ModIndex,
) {
    for (file, pf) in parsed {
        for (base_mod, file_test, file_cfg) in idx.file_mod.get(file).cloned().unwrap_or_default() {
        if file_test { continue; }
        for u in pf.uses.iter().filter(|u| u.is_reexport) {
            let cur_mod = extend_mod(&base_mod, &u.mod_path);
            let re_cfg = file_cfg || u.is_cfg_gated;
            if u.is_glob {
                match resolve_mod_path(&cur_mod, &u.segments, ws, idx) {
                    Some(target_mod) => idx.glob_reexports.entry(cur_mod).or_default().push((target_mod, re_cfg)),
                    None => unresolved_reexport(ctx, ws, idx, file, u, &cur_mod, &u.segments),
                }
            } else if u.segments.len() >= 2 {
                let (mod_segs, item) = (&u.segments[..u.segments.len() - 1], &u.segments[u.segments.len() - 1]);
                let exported = u.alias.clone().unwrap_or_else(|| item.clone());
                match resolve_mod_path(&cur_mod, mod_segs, ws, idx) {
                    Some(target_mod) => {
                        let dk = DeclKey { module: cur_mod.clone(), name: exported };
                        idx.reexports.entry(dk.clone()).or_default().push((target_mod, item.clone(), re_cfg));
                        let list = idx.reexports_by_mod.entry(cur_mod).or_default();
                        if !list.contains(&dk) { list.push(dk); }
                    }
                    None => {
                        unresolved_reexport(ctx, ws, idx, file, u, &cur_mod, mod_segs);
                        if exported != "_" {
                            let uncond = idx.external_reexports_by_mod.entry(cur_mod).or_default().entry(exported).or_insert(false);
                            if !re_cfg { *uncond = true; }
                        }
                    }
                }
            }
        }
        }
    }
}

/// A local `pub use` that does not resolve (for example into a macro-generated module) hides
/// exports from the index, so the crate cannot be judged.
fn unresolved_reexport(
    ctx: &NativeContext<'_>,
    ws: &OrdinaryWorkspace,
    idx: &mut ModIndex,
    file: &Path,
    u: &RustUse,
    cur_mod: &ModKey,
    segments: &[String],
) {
    let mut child = cur_mod.clone();
    child.mod_path.extend(segments.first().cloned());
    let local = is_local_or_ws_path(cur_mod, segments, ws) || idx.known_mods.contains(&child);
    if ctx.options.test(file) || !local {
        return;
    }
    let path = u.segments.join("::");
    let path = if u.is_glob { format!("{path}::*") } else { path };
    idx.unanalyzable.push((
        file.to_path_buf(),
        u.line,
        format!("unresolved Rust re-export `pub use {path}`"),
    ));
    idx.broken_crates.insert(cur_mod.crate_dir.clone());
}

/// Resolve each segment after the longest physical module prefix, including
/// names reached through chained re-exports and alternate cfg bindings.
pub(super) fn imported_modules(
    cur: &ModKey,
    segs: &[String],
    ws: &OrdinaryWorkspace,
    idx: &ModIndex,
) -> Vec<(ModKey, bool)> {
    let Some(target) = module_candidate(cur, segs, ws) else { return Vec::new() };
    descend_modules(target, idx)
}

pub(super) fn descend_modules(mut target: ModKey, idx: &ModIndex) -> Vec<(ModKey, bool)> {
    let mut suffix = Vec::new();
    while !idx.known_mods.contains(&target) || idx.conditional_modules.contains(&target) {
        let Some(name) = target.mod_path.pop() else { return Vec::new() };
        suffix.push(name);
    }
    let mut modules = vec![(target, false)];
    for name in suffix.into_iter().rev() {
        let mut next = Vec::new();
        let mut visited = HashSet::new();
        for (module, gated) in modules {
            let key = DeclKey { module, name: name.clone() };
            follow_all_visited(key, gated, idx, &mut visited, &mut |key, path_cfg| {
                let child = extend_mod(&key.module, std::slice::from_ref(&key.name));
                if idx.known_mods.contains(&child) {
                    let cfg = path_cfg || idx.conditional_modules.contains(&child);
                    next.push((child, cfg));
                }
                // An associated call on a local type cannot use a same-named glob module.
                idx.unconditional_types.contains(key)
                    || idx.external_reexports_by_mod.get(&key.module).and_then(|names| names.get(&key.name)) == Some(&true)
            });
        }
        modules = next;
    }
    modules
}

/// Rust imports can start with a sibling import, even when that sibling
/// occurs later in the source. Expand only unambiguous lexical bindings.
pub(super) struct ImportPrefixes<'a> {
    by_name: HashMap<&'a str, Vec<&'a RustUse>>,
}

impl<'a> ImportPrefixes<'a> {
    pub(super) fn new(file: &'a ParsedRustFile) -> Self {
        let mut by_name: HashMap<&str, Vec<&RustUse>> = HashMap::new();
        for u in file.uses.iter().filter(|u| !u.is_glob) {
            if let Some(name) = u.alias.as_ref().or_else(|| u.segments.last()) {
                by_name.entry(name).or_default().push(u);
            }
        }
        Self { by_name }
    }

    pub(super) fn expand(&self, u: &RustUse) -> (Vec<String>, bool) {
        let mut conditional = u.is_cfg_gated;
        let mut path = u.segments.clone();
        let mut scope = &u.scope;
        let mut seen = HashSet::new();
        while let Some(name) = path.first() {
            if matches!(name.as_str(), "crate" | "self" | "super") || !seen.insert(name.clone()) { break; }
            let Some(bindings) = self.by_name.get(name.as_str()) else { break };
            let visible = || bindings.iter().copied().filter(|b| {
                b.mod_path == u.mod_path && scope.starts_with(&b.scope) && (u.in_cfg_test || !b.in_cfg_test)
            });
            let Some(depth) = visible().map(|b| b.scope.len()).max() else { break };
            let mut candidates = visible().filter(|b| b.scope.len() == depth);
            let Some(binding) = candidates.next() else { break };
            if candidates.next().is_some() || binding.segments.first() == Some(name) { break; }
            conditional |= binding.is_cfg_gated;
            scope = &binding.scope;
            path.splice(..1, binding.segments.iter().cloned());
        }
        (path, conditional)
    }
}
