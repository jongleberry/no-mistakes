//! Package manifest and entry resolution for `types`, `@types`, and
//! `/// <reference types>` ambient lookup.
use super::{make_warning, AmbientWarning};
use crate::codebase::ts_resolver::{declarations_package, normalize_path};
use crate::codebase::ts_source::SourceAccess;
use no_mistakes_ts_analysis::source_access::JsonLoadError;
use serde_json::Value;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

pub(super) fn resolve_package_type_files(
    root: &Path,
    pkg_dir: &Path,
    subpath: &str,
    sources: &dyn SourceAccess,
    warnings: &mut Vec<AmbientWarning>,
) -> Vec<PathBuf> {
    let manifest_path = normalize_path(&pkg_dir.join("package.json"));
    let manifest = match sources.parse_json_path(&manifest_path) {
        Ok(value) => Some(value),
        Err(JsonLoadError::Io(error)) if error.kind() == ErrorKind::NotFound => None,
        Err(error) => {
            warnings.push(make_warning(
                root,
                &manifest_path,
                &format!("could not read package manifest ({error})"),
            ));
            return Vec::new();
        }
    };
    if let Some(exports) = manifest.as_ref().and_then(|m| m.get("exports")) {
        let Some(targets) = declarations_package::exports_subpath_files(exports, subpath) else {
            warnings.push(make_warning(
                root,
                &manifest_path,
                "could not parse package exports for ambient types",
            ));
            return Vec::new();
        };
        return targets
            .into_iter()
            .filter_map(|target| resolve_decl_candidate(&pkg_dir.join(target)))
            .collect();
    }
    let found = if subpath.is_empty() {
        resolve_root_type_entry(pkg_dir, manifest.as_deref())
    } else {
        resolve_subpath_type_entry(pkg_dir, subpath, sources)
    };
    if found.is_empty()
        && manifest
            .as_ref()
            .is_some_and(|m| m.get("typesVersions").is_some())
    {
        warnings.push(make_warning(
            root,
            &manifest_path,
            "package uses typesVersions without a fallback type entry",
        ));
    }
    found
}

fn resolve_root_type_entry(pkg_dir: &Path, manifest: Option<&Value>) -> Vec<PathBuf> {
    if let Some(manifest) = manifest {
        for field in ["types", "typings", "main"] {
            if let Some(entry) = manifest.get(field).and_then(Value::as_str) {
                if let Some(path) = resolve_decl_candidate(&pkg_dir.join(entry)) {
                    return vec![path];
                }
            }
        }
    }
    resolve_index_decl(pkg_dir).into_iter().collect()
}

fn resolve_subpath_type_entry(
    pkg_dir: &Path,
    subpath: &str,
    sources: &dyn SourceAccess,
) -> Vec<PathBuf> {
    let target = normalize_path(&pkg_dir.join(subpath));
    if let Some(path) = resolve_decl_candidate(&target) {
        return vec![path];
    }
    let nested_manifest = normalize_path(&target.join("package.json"));
    if let Ok(manifest) = sources.parse_json_path(&nested_manifest) {
        for field in ["types", "typings", "main"] {
            if let Some(entry) = manifest.get(field).and_then(Value::as_str) {
                if let Some(path) = resolve_decl_candidate(&target.join(entry)) {
                    return vec![path];
                }
            }
        }
    }
    Vec::new()
}

fn resolve_decl_candidate(path: &Path) -> Option<PathBuf> {
    let path = normalize_path(path);
    if path.is_file() {
        return decl_or_ts_sibling(&path);
    }
    if path.is_dir() {
        return resolve_index_decl(&path);
    }
    for ext in ["d.ts", "d.mts", "d.cts", "ts", "mts", "cts"] {
        let mut candidate = path.clone().into_os_string();
        candidate.push(".");
        candidate.push(ext);
        let candidate = PathBuf::from(candidate);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    resolve_index_decl(&path)
}

fn decl_or_ts_sibling(path: &Path) -> Option<PathBuf> {
    let decl = match path.extension().and_then(|ext| ext.to_str()) {
        Some("mjs") => "d.mts",
        Some("cjs") => "d.cts",
        Some("js") => "d.ts",
        _ => return Some(path.to_path_buf()),
    };
    let sibling = path.with_extension(decl);
    sibling.is_file().then_some(sibling)
}

fn resolve_index_decl(dir: &Path) -> Option<PathBuf> {
    for name in ["index.d.ts", "index.d.mts", "index.d.cts", "index.ts"] {
        let candidate = normalize_path(&dir.join(name));
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

pub(super) fn default_type_roots(start_dir: &Path, root: &Path) -> Vec<PathBuf> {
    bounded_ancestors(start_dir, root)
        .into_iter()
        .map(|ancestor| ancestor.join("node_modules").join("@types"))
        .filter(|candidate| candidate.is_dir())
        .collect()
}

pub(super) fn bounded_ancestors(start_dir: &Path, root: &Path) -> Vec<PathBuf> {
    let root = normalize_path(root);
    let mut out = Vec::new();
    for ancestor in start_dir.ancestors() {
        let normalized = normalize_path(ancestor);
        let at_root = normalized == root;
        if !normalized.starts_with(&root) {
            break;
        }
        out.push(normalized);
        if at_root {
            break;
        }
    }
    out
}

pub(super) fn split_package_and_subpath(raw: &str) -> (String, String, String) {
    let (pkg, sub) = if let Some(rest) = raw.strip_prefix('@') {
        match rest.split_once('/') {
            Some((scope, tail)) => match tail.split_once('/') {
                Some((name, sub)) => (format!("@{scope}/{name}"), sub.to_owned()),
                None => (format!("@{scope}/{tail}"), String::new()),
            },
            None => (raw.to_owned(), String::new()),
        }
    } else {
        match raw.split_once('/') {
            Some((name, sub)) => (name.to_owned(), sub.to_owned()),
            None => (raw.to_owned(), String::new()),
        }
    };
    let types_name = pkg
        .strip_prefix('@')
        .and_then(|rest| rest.split_once('/'))
        .map_or_else(|| pkg.clone(), |(scope, name)| format!("{scope}__{name}"));
    (pkg, sub, types_name)
}
