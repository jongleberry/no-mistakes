use super::parse::{ParsedRustFile, RustUse};
use super::resolve_index::{DeclKey, ModIndex, ModKey};
use super::resolve_paths::{extend_mod, follow_all_visited, is_local_or_ws_path, resolve_mod_path};
use crate::codebase::dependencies::graph::rust_test_facts::OrdinaryWorkspace;
use crate::codebase::rules::production_exports_test_only::native::NativeContext;
use std::collections::{BTreeMap, HashSet};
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

/// A module alias has no item declaration. Follow the same re-export edges
/// as an item, but stop at module identities and retain every cfg alternative.
pub(super) fn imported_modules(
    cur: &ModKey,
    segs: &[String],
    ws: &OrdinaryWorkspace,
    idx: &ModIndex,
) -> Vec<ModKey> {
    if let Some(direct) = resolve_mod_path(cur, segs, ws, idx) { return vec![direct]; }
    let Some((name, parent)) = segs.split_last() else { return Vec::new() };
    let Some(module) = resolve_mod_path(cur, parent, ws, idx) else { return Vec::new() };
    let key = DeclKey { module, name: name.clone() };
    let mut modules = Vec::new();
    follow_all_visited(key, false, idx, &mut HashSet::new(), &mut |key, _| {
        let child = extend_mod(&key.module, std::slice::from_ref(&key.name));
        if !idx.known_mods.contains(&child) { return false; }
        modules.push(child);
        true
    });
    modules
}
