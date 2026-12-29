use super::parse::RustVisibility;
use super::resolve_index::{DeclKey, ModIndex, ModKey};
use super::resolve_paths::follow_reexports_all;
use crate::codebase::dependencies::graph::rust_test_facts::OrdinaryWorkspace;
use crate::codebase::rules::production_exports_test_only::native::NativeContext;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::PathBuf;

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
                    || consumer
                        .mod_path
                        .starts_with(&owner.mod_path[..owner.mod_path.len() - 1]))
        }
        RustVisibility::In(path) => {
            same_target(consumer, owner)
                && restriction(&owner.mod_path, path)
                    .is_some_and(|module| consumer.mod_path.starts_with(&module))
        }
    }
}

/// The module a `pub(in path)` names: `crate` is the root, `self` the owner and `super` its parent.
fn restriction(owner: &[String], path: &[String]) -> Option<Vec<String>> {
    let mut module = match path.first().map(String::as_str) {
        Some("crate") => Vec::new(),
        _ => owner.to_vec(),
    };
    for segment in path {
        match segment.as_str() {
            "crate" | "self" => {}
            "super" => {
                module.pop()?;
            }
            name => module.push(name.to_owned()),
        }
    }
    Some(module)
}

/// A glob imports only modules visible from the importing scope. The
/// visibility belongs to the declaration in its parent module.
pub(super) fn visible_module(consumer: &ModKey, child: &ModKey, idx: &ModIndex) -> bool {
    // Test-only files have module identities but no production declaration.
    let Some(visibilities) = idx.module_vis.get(child) else {
        return false;
    };
    let mut parent = child.clone();
    parent.mod_path.pop();
    visibilities
        .iter()
        .any(|vis| can_see(consumer, &parent, vis))
}

pub(super) fn resolve_platform_exports(
    ctx: &NativeContext<'_>,
    idx: &ModIndex,
) -> HashSet<DeclKey> {
    let mut consumed = HashSet::new();
    for (file, names) in ctx.options.platform_exports() {
        for (mk, _, _) in idx.file_mod.get(file).into_iter().flatten() {
            for name in names {
                for (found, _) in follow_reexports_all(
                    DeclKey {
                        module: mk.clone(),
                        name: name.clone(),
                    },
                    idx,
                ) {
                    consumed.insert(found);
                }
            }
        }
    }
    consumed
}

pub(super) fn is_local_or_ws_path(cur: &ModKey, segs: &[String], ws: &OrdinaryWorkspace) -> bool {
    let Some(first) = segs.first() else {
        return false;
    };
    matches!(first.as_str(), "crate" | "super" | "self")
        || ws
            .packages
            .get(&cur.crate_dir)
            .is_some_and(|pkg| first == &pkg.library_name || pkg.dep_aliases.contains_key(first))
}

pub(super) type ScopedMap<V> = HashMap<(Vec<String>, Vec<usize>, String), V>;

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
