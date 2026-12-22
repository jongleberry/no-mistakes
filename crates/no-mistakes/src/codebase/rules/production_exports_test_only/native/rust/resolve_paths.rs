use super::parse::RustVisibility;
use super::parse_bindings::RustNs;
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
/// A module's own declarations and explicit `pub use` re-exports win over its glob re-exports
/// in the same namespace at every level of a re-export chain.
pub(super) fn collect_module_exports(module: &ModKey, idx: &ModIndex) -> Vec<(String, DeclKey)> {
    let mut active = HashSet::new();
    let map = collect_module_exports_rec(module, idx, &mut active);
    map.into_iter()
        .flat_map(|((name, _ns), decls)| decls.into_iter().map(move |dk| (name.clone(), dk)))
        .collect()
}

fn collect_module_exports_rec(
    module: &ModKey,
    idx: &ModIndex,
    active: &mut HashSet<ModKey>,
) -> HashMap<(String, RustNs), HashSet<DeclKey>> {
    let mut out: HashMap<(String, RustNs), HashSet<DeclKey>> = HashMap::new();
    if !active.insert(module.clone()) {
        return out;
    }
    let mut insert_direct = |name: &str, dk: DeclKey| {
        let ns = idx.decls.get(&dk).map_or(RustNs::BOTH, |(_, d)| d.ns);
        for bit in [RustNs::TYPE, RustNs::VALUE] {
            if ns.contains(bit) {
                out.entry((name.to_owned(), bit)).or_default().insert(dk.clone());
            }
        }
    };
    for key in idx.decls.keys().filter(|k| &k.module == module) {
        insert_direct(&key.name, key.clone());
    }
    for key in idx.reexports.keys().filter(|k| &k.module == module) {
        if let Some(resolved) = follow_reexports(key.clone(), idx) {
            insert_direct(&key.name, resolved);
        }
    }
    let direct_keys: HashSet<(String, RustNs)> = out.keys().cloned().collect();
    for target in idx.glob_reexports.get(module).into_iter().flatten() {
        for (k, decls) in collect_module_exports_rec(target, idx, active) {
            if !direct_keys.contains(&k) {
                out.entry(k).or_default().extend(decls);
            }
        }
    }
    active.remove(module);
    out
}

pub(super) fn resolve_platform_exports(ctx: &NativeContext<'_>, idx: &ModIndex) -> HashSet<DeclKey> {
    let mut consumed = HashSet::new();
    for (file, names) in ctx.options.platform_exports() {
        for (mk, _) in idx.file_mod.get(file).into_iter().flatten() {
            for name in names {
                if let Some(found) = follow_reexports(DeclKey { module: mk.clone(), name: name.clone() }, idx) {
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
