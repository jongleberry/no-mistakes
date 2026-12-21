use super::resolve_helpers::ParentModMap;
use super::types::RustFileInvocations;
use crate::codebase::ts_source::SourceStore;
use crate::fx::{fx_map, FxHashMap, FxHashSet};
use std::path::{Path, PathBuf};

pub(super) fn discover_target_roots(
    package_roots: &[PathBuf],
    files: &FxHashMap<PathBuf, RustFileInvocations>,
    sources: &SourceStore,
) -> (
    FxHashMap<String, Option<PathBuf>>,
    FxHashMap<PathBuf, String>,
) {
    let mut crate_roots: FxHashMap<String, Option<PathBuf>> = fx_map();
    let mut sorted_roots: Vec<&PathBuf> = package_roots.iter().collect();
    sorted_roots.sort_by_key(|p| std::cmp::Reverse(p.components().count()));

    let mut target_roots: FxHashMap<PathBuf, String> = fx_map();
    for pkg_root in &sorted_roots {
        let pkg_meta = read_cargo_targets(pkg_root, sources);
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
            target_roots.insert(lib_path.clone(), pkg_meta.lib_name.clone());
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
) -> FxHashMap<PathBuf, (String, PathBuf)> {
    let mut file_crate = fx_map();
    for file in files.keys() {
        if let Some(root_file) = walk_to_target_root(file, target_roots, parent_mod_files) {
            if let Some(name) = target_roots.get(&root_file) {
                file_crate.insert(file.clone(), (name.clone(), root_file));
            }
        }
    }
    file_crate
}

fn walk_to_target_root(
    file: &Path,
    target_roots: &FxHashMap<PathBuf, String>,
    parent_mod_files: &ParentModMap,
) -> Option<PathBuf> {
    let mut cur = file;
    let mut visited: FxHashSet<&Path> = Default::default();
    loop {
        if target_roots.contains_key(cur) {
            return Some(cur.to_path_buf());
        }
        if !visited.insert(cur) {
            return None;
        }
        let Some(Some((parent, _))) = parent_mod_files.get(cur) else {
            return None;
        };
        cur = parent.as_path();
    }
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

struct CargoTargetMeta {
    pkg_name: String,
    lib_name: String,
    lib_path: Option<PathBuf>,
    explicit_targets: Vec<(PathBuf, String)>,
}

fn read_cargo_targets(pkg_root: &Path, sources: &SourceStore) -> CargoTargetMeta {
    let default_name = pkg_root
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("crate")
        .replace('-', "_");
    let manifest_path = pkg_root.join("Cargo.toml");
    let Ok(text) = sources.read_path(&manifest_path) else {
        return CargoTargetMeta {
            pkg_name: default_name.clone(),
            lib_name: default_name,
            lib_path: None,
            explicit_targets: Vec::new(),
        };
    };
    let Ok(value) = toml::from_str::<toml::Value>(&text) else {
        return CargoTargetMeta {
            pkg_name: default_name.clone(),
            lib_name: default_name,
            lib_path: None,
            explicit_targets: Vec::new(),
        };
    };
    let pkg_name = value
        .get("package")
        .and_then(|p| p.get("name"))
        .and_then(toml::Value::as_str)
        .map(|s| s.replace('-', "_"))
        .unwrap_or(default_name);
    let lib = value.get("lib");
    let lib_name = lib
        .and_then(|l| l.get("name"))
        .and_then(toml::Value::as_str)
        .map(|s| s.replace('-', "_"))
        .unwrap_or_else(|| pkg_name.clone());
    let lib_path = lib
        .and_then(|l| l.get("path"))
        .and_then(toml::Value::as_str)
        .map(|p| crate::codebase::ts_resolver::normalize_path(&pkg_root.join(p)));
    let mut explicit_targets = Vec::new();
    for section in ["bin", "test", "example", "bench"] {
        if let Some(arr) = value.get(section).and_then(toml::Value::as_array) {
            for item in arr {
                if let Some(p) = item.get("path").and_then(toml::Value::as_str) {
                    let name = item
                        .get("name")
                        .and_then(toml::Value::as_str)
                        .map(|s| s.replace('-', "_"))
                        .unwrap_or_else(|| pkg_name.clone());
                    let norm = crate::codebase::ts_resolver::normalize_path(&pkg_root.join(p));
                    explicit_targets.push((norm, name));
                }
            }
        }
    }
    CargoTargetMeta {
        pkg_name,
        lib_name,
        lib_path,
        explicit_targets,
    }
}
