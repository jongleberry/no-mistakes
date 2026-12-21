use super::parse::RustVisibility;
use super::resolve_index::{DeclKey, ModIndex, ModKey};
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
    idx.known_mods.contains(&target).then_some(target)
}

pub(super) fn resolve_item_path(
    cur: &ModKey,
    segs: &[String],
    ws: &OrdinaryWorkspace,
    idx: &ModIndex,
) -> Option<DeclKey> {
    if segs.len() < 2 {
        return None;
    }
    let target_mod = resolve_mod_path(cur, &segs[..segs.len() - 1], ws, idx)?;
    follow_reexports(DeclKey { module: target_mod, name: segs.last()?.clone() }, idx)
}

pub(super) fn follow_reexports(key: DeclKey, idx: &ModIndex) -> Option<DeclKey> {
    follow_visited(key, idx, &mut HashSet::new())
}

/// `visited` is shared across glob branches so modules that glob re-export each other end the walk.
fn follow_visited(mut key: DeclKey, idx: &ModIndex, visited: &mut HashSet<DeclKey>) -> Option<DeclKey> {
    while visited.insert(key.clone()) {
        if idx.decls.contains_key(&key) {
            return Some(key);
        }
        if let Some((target_mod, target_name)) = idx.reexports.get(&key) {
            key = DeclKey { module: target_mod.clone(), name: target_name.clone() };
            continue;
        }
        if let Some(globs) = idx.glob_reexports.get(&key.module) {
            for target_mod in globs {
                let next = DeclKey { module: target_mod.clone(), name: key.name.clone() };
                if let Some(found) = follow_visited(next, idx, visited) {
                    return Some(found);
                }
            }
        }
        return None;
    }
    None
}

/// Each export with the name a glob importer spells it by (a `pub use … as alias` renames it).
pub(super) fn collect_module_exports(module: &ModKey, idx: &ModIndex) -> Vec<(String, DeclKey)> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    let mut pending = vec![module.clone()];
    while let Some(current) = pending.pop() {
        if !seen.insert(current.clone()) {
            continue;
        }
        out.extend(idx.decls.keys().filter(|k| k.module == current).map(|k| (k.name.clone(), k.clone())));
        for key in idx.reexports.keys().filter(|k| k.module == current) {
            if let Some(resolved) = follow_reexports(key.clone(), idx) {
                out.push((key.name.clone(), resolved));
            }
        }
        pending.extend(idx.glob_reexports.get(&current).into_iter().flatten().cloned());
    }
    out
}

fn same_target(a: &ModKey, b: &ModKey) -> bool {
    a.crate_dir == b.crate_dir && a.target == b.target
}

pub(super) fn can_see(consumer: &ModKey, owner: &ModKey, vis: &RustVisibility) -> bool {
    match vis {
        RustVisibility::Public => true,
        RustVisibility::Crate => same_target(consumer, owner),
        RustVisibility::Super => {
            same_target(consumer, owner)
                && (owner.mod_path.len() <= 1
                    || consumer.mod_path.starts_with(&owner.mod_path[..owner.mod_path.len() - 1]))
        }
        RustVisibility::In(path) => {
            if !same_target(consumer, owner) {
                return false;
            }
            let prefix: Vec<&str> = path.iter().map(String::as_str).filter(|s| *s != "crate").collect();
            consumer.mod_path.len() >= prefix.len()
                && consumer.mod_path.iter().zip(prefix).all(|(a, b)| a == b)
        }
    }
}

pub(super) fn resolve_platform_exports(ctx: &NativeContext<'_>, idx: &ModIndex) -> HashSet<DeclKey> {
    let mut consumed = HashSet::new();
    for (file, names) in ctx.options.platform_exports() {
        let Some((mk, _)) = idx.file_mod.get(file) else { continue };
        for name in names {
            if let Some(found) = follow_reexports(DeclKey { module: mk.clone(), name: name.clone() }, idx) {
                consumed.insert(found);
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
