use super::cargo_meta::read_cargo_targets;
use super::resolve_helpers::{FileCrateMap, ParentModMap};
use super::types::RustFileInvocations;
use crate::codebase::ts_source::SourceStore;
use crate::fx::{fx_map, FxHashMap};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

pub(super) fn discover_target_roots(
    package_roots: &[PathBuf],
    files: &FxHashMap<PathBuf, RustFileInvocations>,
    sources: &SourceStore,
    parse_errors: &mut HashMap<PathBuf, String>,
) -> (
    FxHashMap<String, Option<PathBuf>>,
    FxHashMap<PathBuf, String>,
) {
    let mut crate_roots: FxHashMap<String, Option<PathBuf>> = fx_map();
    let mut sorted_roots: Vec<&PathBuf> = package_roots.iter().collect();
    sorted_roots.sort_by_key(|p| std::cmp::Reverse(p.components().count()));

    let mut target_roots: FxHashMap<PathBuf, String> = fx_map();
    for pkg_root in &sorted_roots {
        let pkg_meta = read_cargo_targets(pkg_root, sources, parse_errors);
        let lib_path = pkg_meta
            .lib_path
            .unwrap_or_else(|| pkg_root.join("src").join("lib.rs"));
        let main_path = pkg_root.join("src").join("main.rs");
        let has_lib = files.contains_key(&lib_path);
        if has_lib {
            insert_crate_root(
                &mut crate_roots,
                pkg_meta.lib_name.clone(),
                lib_path.clone(),
            );
            target_roots.insert(lib_path, pkg_meta.lib_name);
        }
        if files.contains_key(&main_path) {
            if !has_lib {
                insert_crate_root(
                    &mut crate_roots,
                    pkg_meta.pkg_name.clone(),
                    main_path.clone(),
                );
            }
            target_roots.insert(main_path, pkg_meta.pkg_name.clone());
        }
        for (path, name) in pkg_meta.explicit_targets {
            if files.contains_key(&path) {
                target_roots.entry(path).or_insert(name);
            }
        }
        for file in files.keys().filter(|f| f.starts_with(pkg_root)) {
            if let Some(name) = convention_target_name(pkg_root, file) {
                target_roots.entry(file.clone()).or_insert(name);
            }
        }
    }
    (crate_roots, target_roots)
}

fn insert_crate_root(
    crate_roots: &mut FxHashMap<String, Option<PathBuf>>,
    name: String,
    path: PathBuf,
) {
    match crate_roots.get_mut(&name) {
        None => {
            crate_roots.insert(name, Some(path));
        }
        Some(existing) if existing.as_ref() != Some(&path) => {
            *existing = None;
        }
        _ => {}
    }
}

pub(super) fn map_file_crates(
    files: &FxHashMap<PathBuf, RustFileInvocations>,
    target_roots: &FxHashMap<PathBuf, String>,
    parent_mod_files: &ParentModMap,
) -> FileCrateMap {
    let mut file_crates = fx_map();
    for file in files.keys() {
        let mut above: Vec<&Path> = vec![file];
        let mut crates: Vec<(String, PathBuf)> = Vec::new();
        let mut next = 0;
        while let Some(current) = above.get(next).copied() {
            next += 1;
            if let Some(name) = target_roots.get(current) {
                crates.push((name.clone(), current.to_path_buf()));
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

fn convention_target_name(pkg_root: &Path, file: &Path) -> Option<String> {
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
