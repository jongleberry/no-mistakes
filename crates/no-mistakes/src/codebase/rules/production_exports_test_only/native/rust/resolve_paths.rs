use super::parse::RustVisibility;
use super::resolve_index::{DeclKey, ModIndex, ModKey};
use super::resolve_reexports::imported_modules;
use crate::codebase::dependencies::graph::rust_test_facts::OrdinaryWorkspace;
use crate::codebase::rules::production_exports_test_only::native::NativeContext;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::PathBuf;

pub(super) fn extend_mod(base: &ModKey, inline: &[String]) -> ModKey {
    let mut mod_path = base.mod_path.clone();
    mod_path.extend(inline.iter().cloned());
    ModKey { crate_dir: base.crate_dir.clone(), target: base.target.clone(), mod_path }
}

pub(super) fn resolve_mod_path(
    cur: &ModKey,
    segs: &[String],
    ws: &OrdinaryWorkspace,
    idx: &ModIndex,
) -> Option<ModKey> {
    module_candidate(cur, segs, ws).filter(|target| idx.known_mods.contains(target))
}

pub(super) fn module_candidate(cur: &ModKey, segs: &[String], ws: &OrdinaryWorkspace) -> Option<ModKey> {
    if segs.is_empty() {
        return Some(cur.clone());
    }
    let (first, rest) = (&segs[0], &segs[1..]);
    let mut target = match first.as_str() {
        "crate" => ModKey {
            crate_dir: cur.crate_dir.clone(),
            target: cur.target.clone(),
            mod_path: Vec::new(),
        },
        "self" => cur.clone(),
        "super" => {
            let mut mp = cur.mod_path.clone();
            mp.pop()?;
            ModKey { crate_dir: cur.crate_dir.clone(), target: cur.target.clone(), mod_path: mp }
        }
        other => {
            let pkg = ws.packages.get(&cur.crate_dir)?;
            if other == pkg.library_name {
                ModKey { crate_dir: cur.crate_dir.clone(), target: String::new(), mod_path: Vec::new() }
            } else if let Some(dep_dir) = pkg.dep_aliases.get(other) {
                ModKey { crate_dir: dep_dir.clone(), target: String::new(), mod_path: Vec::new() }
            } else {
                let mut mp = cur.mod_path.clone();
                mp.push(other.to_owned());
                ModKey { crate_dir: cur.crate_dir.clone(), target: cur.target.clone(), mod_path: mp }
            }
        }
    };
    for seg in rest {
        if seg == "super" {
            target.mod_path.pop()?;
        } else if seg != "self" {
            target.mod_path.push(seg.clone());
        }
    }
    Some(target)
}

pub(super) fn resolve_item_path_all(
    cur: &ModKey,
    segs: &[String],
    ws: &OrdinaryWorkspace,
    idx: &ModIndex,
) -> Vec<(DeclKey, bool)> {
    if segs.len() < 2 {
        return Vec::new();
    }
    let (name, parent) = segs.split_last().expect("at least two segments");
    imported_modules(cur, parent, ws, idx)
        .into_iter()
        .flat_map(|module| follow_reexports_all(DeclKey { module, name: name.clone() }, idx))
        .collect()
}

/// Follows explicit and glob re-exports, keeping every `#[cfg]` alternative along the way.
/// Each returned pair is `(decl_key, is_cfg_gated)`.
pub(super) fn follow_reexports_all(key: DeclKey, idx: &ModIndex) -> Vec<(DeclKey, bool)> {
    let mut out = Vec::new();
    let mut visited = HashSet::new();
    follow_all_visited(key, false, idx, &mut visited, &mut |key, cfg| {
        let Some((_, decl)) = idx.decls.get(key) else { return false };
        push_decl_cfg(&mut out, key.clone(), cfg || decl.is_cfg_gated);
        !decl.is_cfg_gated
    });
    out
}

fn push_decl_cfg(out: &mut Vec<(DeclKey, bool)>, dk: DeclKey, cfg: bool) {
    if let Some((_, existing)) = out.iter_mut().find(|(k, _)| k == &dk) {
        *existing &= cfg;
    } else {
        out.push((dk, cfg));
    }
}

/// `visited` tracks `(DeclKey, path_cfg)` so glob re-export cycles terminate.
pub(super) fn follow_all_visited(
    key: DeclKey,
    path_cfg: bool,
    idx: &ModIndex,
    visited: &mut HashSet<(DeclKey, bool)>,
    visit: &mut impl FnMut(&DeclKey, bool) -> bool,
) {
    if !visited.insert((key.clone(), path_cfg)) {
        return;
    }
    let mut has_uncond_direct = visit(&key, path_cfg);
    if let Some(targets) = idx.reexports.get(&key) {
        for (target_mod, target_name, re_cfg) in targets {
            let next = DeclKey { module: target_mod.clone(), name: target_name.clone() };
            follow_all_visited(next, path_cfg || *re_cfg, idx, visited, visit);
            if !*re_cfg {
                has_uncond_direct = true;
            }
        }
    }
    if !has_uncond_direct {
        if let Some(globs) = idx.glob_reexports.get(&key.module) {
            for (target_mod, glob_cfg) in globs {
                let next = DeclKey { module: target_mod.clone(), name: key.name.clone() };
                follow_all_visited(next, path_cfg || *glob_cfg, idx, visited, visit);
            }
        }
    }
}

pub(super) fn resolve_platform_exports(ctx: &NativeContext<'_>, idx: &ModIndex) -> HashSet<DeclKey> {
    let mut consumed = HashSet::new();
    for (file, names) in ctx.options.platform_exports() {
        for (mk, _, _) in idx.file_mod.get(file).into_iter().flatten() {
            for name in names {
                for (found, _) in follow_reexports_all(DeclKey { module: mk.clone(), name: name.clone() }, idx) {
                    consumed.insert(found);
                }
            }
        }
    }
    consumed
}

pub(super) fn is_local_or_ws_path(cur: &ModKey, segs: &[String], ws: &OrdinaryWorkspace) -> bool {
    let Some(first) = segs.first() else { return false };
    matches!(first.as_str(), "crate" | "super" | "self")
        || ws.packages.get(&cur.crate_dir).is_some_and(|pkg| {
            first == &pkg.library_name || pkg.dep_aliases.contains_key(first)
        })
}

pub(super) type ScopedMap<V> = HashMap<(Vec<String>, Vec<usize>, String), V>;

pub(super) fn lookup_scoped<'a, V>(
    map: &'a ScopedMap<V>,
    mod_path: &[String],
    scope: &[usize],
    name: &str,
) -> Option<&'a V> {
    for len in (0..=scope.len()).rev() {
        let key = (mod_path.to_vec(), scope[..len].to_vec(), name.to_owned());
        if let Some(val) = map.get(&key) {
            return Some(val);
        }
    }
    None
}

pub(super) fn is_affected_by_broken_crate(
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
