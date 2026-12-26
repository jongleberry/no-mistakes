use super::resolve_cargo_deps::TargetInfo;
use super::resolve_index::Module;
use super::types::RustFileInvocations;
use crate::fx::{fx_map, FxHashMap, FxHashSet};
use std::path::{Path, PathBuf};

/// Maps `(declaring file, inline mod path, child name)` to every resolved
/// module file in path order. `#[cfg]` alternatives under one name are kept.
pub(super) type ChildModMap = FxHashMap<(PathBuf, Vec<String>, String), Vec<PathBuf>>;
/// Maps a module file to every module that declares it, in path order. `mod
/// common;` in each test file gives `common` one parent per test crate.
pub(super) type ParentModMap = FxHashMap<PathBuf, Vec<Module>>;
/// Maps a file to the name and root file of every crate it is part of.
pub(super) type FileCrateMap = FxHashMap<PathBuf, Vec<(String, PathBuf)>>;

pub(super) fn build_mod_links(
    files: &FxHashMap<PathBuf, RustFileInvocations>,
    target_info: &FxHashMap<PathBuf, TargetInfo>,
) -> (ChildModMap, ParentModMap) {
    let mut children: ChildModMap = fx_map();
    let mut parents: ParentModMap = fx_map();
    let mut visited: FxHashSet<(PathBuf, bool)> = FxHashSet::default();
    let mut reached: FxHashSet<PathBuf> = FxHashSet::default();

    let mut roots: Vec<PathBuf> = target_info.keys().cloned().collect();
    roots.sort();
    let mut pending: Vec<(PathBuf, bool)> = roots.into_iter().map(|r| (r, true)).collect();
    drain_worklist(
        files,
        target_info,
        &mut pending,
        &mut visited,
        &mut reached,
        &mut children,
        &mut parents,
    );

    let mut unreached: Vec<PathBuf> = files
        .keys()
        .filter(|f| !reached.contains(*f))
        .cloned()
        .collect();
    unreached.sort();
    for file in unreached {
        if reached.contains(&file) {
            continue;
        }
        pending.push((file, false));
        drain_worklist(
            files,
            target_info,
            &mut pending,
            &mut visited,
            &mut reached,
            &mut children,
            &mut parents,
        );
    }

    for targets in children.values_mut() {
        targets.sort();
        targets.dedup();
    }
    for declaring in parents.values_mut() {
        declaring.sort();
        declaring.dedup();
    }
    (children, parents)
}

fn drain_worklist(
    files: &FxHashMap<PathBuf, RustFileInvocations>,
    target_info: &FxHashMap<PathBuf, TargetInfo>,
    pending: &mut Vec<(PathBuf, bool)>,
    visited: &mut FxHashSet<(PathBuf, bool)>,
    reached: &mut FxHashSet<PathBuf>,
    children: &mut ChildModMap,
    parents: &mut ParentModMap,
) {
    while let Some((file, directory_owned)) = pending.pop() {
        if !visited.insert((file.clone(), directory_owned)) {
            continue;
        }
        reached.insert(file.clone());
        let Some(parsed) = files.get(&file) else {
            continue;
        };
        let Some(dir) = file.parent() else {
            continue;
        };
        let stem = file.file_stem().and_then(|s| s.to_str()).unwrap_or("");
        let is_dir_root = directory_owned
            || target_info.contains_key(&file)
            || matches!(stem, "lib" | "main" | "mod");
        let base_dir = if is_dir_root {
            dir.to_path_buf()
        } else {
            dir.join(stem)
        };
        for ext in &parsed.external_mods {
            let mut sub_dir = base_dir.clone();
            for seg in &ext.mod_path {
                sub_dir.push(seg);
            }
            let target = resolve_external_mod(&file, &sub_dir, ext, files);
            if let Some(target) = target {
                children
                    .entry((file.clone(), ext.mod_path.clone(), ext.name.clone()))
                    .or_default()
                    .push(target.clone());
                let link = (file.clone(), ext.mod_path.clone());
                parents.entry(target.clone()).or_default().push(link);
                pending.push((target, ext.explicit_path.is_some()));
            }
        }
    }
}

fn resolve_external_mod(
    file: &Path,
    sub_dir: &Path,
    ext: &super::types::RustExternalMod,
    files: &FxHashMap<PathBuf, RustFileInvocations>,
) -> Option<PathBuf> {
    if let Some(explicit) = ext.explicit_path.as_deref() {
        return super::super::modules::explicit_mod_path(
            file,
            !ext.mod_path.is_empty(),
            sub_dir,
            Path::new(explicit),
        )
        .filter(|p| files.contains_key(p));
    }
    let matched: Vec<PathBuf> = [
        sub_dir.join(format!("{}.rs", ext.name)),
        sub_dir.join(&ext.name).join("mod.rs"),
    ]
    .into_iter()
    .filter(|c| files.contains_key(c))
    .collect();
    match matched.as_slice() {
        [only] => Some(only.clone()),
        _ => None,
    }
}
