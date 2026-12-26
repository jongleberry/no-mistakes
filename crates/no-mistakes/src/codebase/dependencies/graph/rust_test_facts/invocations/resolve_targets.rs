use super::resolve_cargo_deps::TargetInfo;
use super::resolve_mod_links::{FileCrateMap, ParentModMap};
use super::types::RustFileInvocations;
use crate::fx::{fx_map, FxHashMap};
use std::path::{Path, PathBuf};

pub(super) fn map_file_crates(
    files: &FxHashMap<PathBuf, RustFileInvocations>,
    target_info: &FxHashMap<PathBuf, TargetInfo>,
    parent_mod_files: &ParentModMap,
) -> FileCrateMap {
    let mut file_crates = fx_map();
    for file in files.keys() {
        let mut above: Vec<&Path> = vec![file];
        let mut crates: Vec<(String, PathBuf)> = Vec::new();
        let mut next = 0;
        while let Some(current) = above.get(next).copied() {
            next += 1;
            if let Some(info) = target_info.get(current) {
                crates.push((info.name.clone(), current.to_path_buf()));
                continue;
            }
            for (parent, _) in parent_mod_files.get(current).into_iter().flatten() {
                if !above.contains(&parent.as_path()) {
                    above.push(parent);
                }
            }
        }
        if !crates.is_empty() {
            crates.sort();
            file_crates.insert(file.clone(), crates);
        }
    }
    file_crates
}

pub(super) fn convention_target_name(pkg_root: &Path, file: &Path) -> Option<String> {
    let rel = file.strip_prefix(pkg_root).ok()?;
    let comps: Vec<&str> = rel
        .components()
        .filter_map(|c| c.as_os_str().to_str())
        .collect();
    match comps.as_slice() {
        ["src", "bin", f] if f.ends_with(".rs") => stem_ident(f),
        ["src", "bin", dir, "main.rs"] => Some(dir.replace('-', "_")),
        ["tests" | "examples" | "benches", f] if f.ends_with(".rs") => stem_ident(f),
        ["tests" | "examples" | "benches", dir, "main.rs"] => Some(dir.replace('-', "_")),
        _ => None,
    }
}

fn stem_ident(file_name: &str) -> Option<String> {
    let stem = file_name.strip_suffix(".rs")?;
    (!stem.is_empty()).then(|| stem.replace('-', "_"))
}
