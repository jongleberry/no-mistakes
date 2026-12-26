use super::super::manifests::workspace_deps::parse::{detect_build_script, Patches};
use super::resolve_cargo_deps::{CrateDepTarget, TargetInfo, TargetKind};
use super::resolve_targets::convention_target_name;
use crate::codebase::lang_frontends::source_text::SourceLanguage;
use crate::codebase::ts_resolver::normalize_path;
use crate::codebase::ts_source::SourceStore;
use crate::fx::{FxHashMap, PathSet};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

pub(super) struct ParsedManifest {
    pub pkg_root: PathBuf,
    pub lib_name: String,
    pub lib_path: Option<PathBuf>,
    pub raw: Option<toml::Value>,
}

pub(super) fn read_toml_or_record(
    path: PathBuf,
    sources: &SourceStore,
    parse_errors: &mut HashMap<PathBuf, String>,
) -> Option<toml::Value> {
    match sources.read_path(&path) {
        Ok(text) => toml::from_str::<toml::Value>(&text).ok(),
        Err(err) => {
            if !matches!(path.try_exists(), Ok(false)) {
                sources.record_unread_source(&path, SourceLanguage::Rust, &err);
                parse_errors.insert(path, err.to_string());
            }
            None
        }
    }
}

pub(super) fn merge_dep_target(left: CrateDepTarget, right: CrateDepTarget) -> CrateDepTarget {
    if left == right {
        return left;
    }
    let mut libs = Vec::new();
    for item in [left, right] {
        match item {
            CrateDepTarget::Local(p) => libs.push(p),
            CrateDepTarget::Ambiguous(ps) => libs.extend(ps),
            CrateDepTarget::External(_) => {}
        }
    }
    libs.sort();
    libs.dedup();
    CrateDepTarget::Ambiguous(libs)
}

pub(super) fn classify_non_path_dep(
    real_pkg: &str,
    patches: Option<&Patches>,
    pkg_lib_by_dir: &FxHashMap<PathBuf, PathBuf>,
) -> CrateDepTarget {
    let Some(patch_dirs) = patches.and_then(|m| m.get(real_pkg)) else {
        return CrateDepTarget::External(real_pkg.replace('-', "_"));
    };
    let mut libs: Vec<PathBuf> = patch_dirs
        .iter()
        .filter_map(|d| pkg_lib_by_dir.get(d).cloned())
        .collect();
    libs.sort();
    libs.dedup();
    // Without checking version/source compatibility, a patch cannot be proven active.
    CrateDepTarget::Ambiguous(libs)
}

pub(super) fn read_manifest(
    pkg_root: &Path,
    file_set: &PathSet,
    sources: &SourceStore,
    target_info: &mut FxHashMap<PathBuf, TargetInfo>,
    parse_errors: &mut HashMap<PathBuf, String>,
) -> ParsedManifest {
    let default_name = pkg_root
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("crate")
        .replace('-', "_");
    let raw = read_toml_or_record(pkg_root.join("Cargo.toml"), sources, parse_errors);
    let pkg_tbl = raw
        .as_ref()
        .and_then(|v| v.get("package"))
        .and_then(toml::Value::as_table);
    let pkg_name = pkg_tbl
        .and_then(|t| t.get("name"))
        .and_then(toml::Value::as_str)
        .map_or_else(|| default_name.clone(), |s| s.replace('-', "_"));
    let lib_tbl = raw.as_ref().and_then(|v| v.get("lib"));
    let lib_name = lib_tbl
        .and_then(|l| l.get("name"))
        .and_then(toml::Value::as_str)
        .map_or_else(|| pkg_name.clone(), |s| s.replace('-', "_"));
    let lib_candidate = lib_tbl
        .and_then(|l| l.get("path"))
        .and_then(toml::Value::as_str)
        .map_or_else(
            || pkg_root.join("src").join("lib.rs"),
            |p| normalize_path(&pkg_root.join(p)),
        );
    let lib_path = file_set.contains(&lib_candidate).then_some(lib_candidate);
    if let Some(ref path) = lib_path {
        insert_target(
            target_info,
            path.clone(),
            lib_name.clone(),
            pkg_root,
            TargetKind::Lib,
        );
    }
    if let Some(script) = pkg_tbl.and_then(|t| detect_build_script(pkg_root, t, file_set)) {
        if file_set.contains(&script) {
            insert_target(
                target_info,
                script,
                "build_script".to_string(),
                pkg_root,
                TargetKind::BuildScript,
            );
        }
    }
    let main_path = pkg_root.join("src").join("main.rs");
    if file_set.contains(&main_path) {
        insert_target(
            target_info,
            main_path,
            pkg_name.clone(),
            pkg_root,
            TargetKind::Other,
        );
    }
    if let Some(ref val) = raw {
        for section in ["bin", "test", "example", "bench"] {
            for item in val
                .get(section)
                .and_then(toml::Value::as_array)
                .into_iter()
                .flatten()
            {
                if let Some(p) = item.get("path").and_then(toml::Value::as_str) {
                    let name = item
                        .get("name")
                        .and_then(toml::Value::as_str)
                        .map_or_else(|| pkg_name.clone(), |s| s.replace('-', "_"));
                    let norm = normalize_path(&pkg_root.join(p));
                    if file_set.contains(&norm) {
                        insert_target(target_info, norm, name, pkg_root, TargetKind::Other);
                    }
                }
            }
        }
    }
    for file in file_set.iter().filter(|f| f.starts_with(pkg_root)) {
        if let Some(name) = convention_target_name(pkg_root, file) {
            insert_target(target_info, file.clone(), name, pkg_root, TargetKind::Other);
        }
    }
    ParsedManifest {
        pkg_root: pkg_root.to_path_buf(),
        lib_name,
        lib_path,
        raw,
    }
}

fn insert_target(
    map: &mut FxHashMap<PathBuf, TargetInfo>,
    path: PathBuf,
    name: String,
    pkg_root: &Path,
    kind: TargetKind,
) {
    map.entry(path).or_insert_with(|| TargetInfo {
        name,
        pkg_root: pkg_root.to_path_buf(),
        kind,
    });
}

pub(super) fn merge_target_deps(results: Vec<Option<CrateDepTarget>>) -> Option<CrateDepTarget> {
    if results.iter().all(Option::is_none) {
        return None;
    }
    let first = results.first().cloned().flatten();
    if first.is_some() && results.iter().all(|r| *r == first) {
        return first;
    }
    let mut merged = CrateDepTarget::Ambiguous(Vec::new());
    for item in results.into_iter().flatten() {
        merged = merge_dep_target(merged, item);
    }
    Some(merged)
}
