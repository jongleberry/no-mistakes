//! Directory enumeration and ancestor helpers for `@types` and `typeRoots`.
use super::super::packages::resolve_package_type_files;
use super::super::{make_warning, push_walk_warning, AmbientWarning};
use crate::codebase::ts_resolver::{normalize_path, TsConfigDeclarationScope};
use crate::codebase::ts_source::SourceAccess;
use crate::fx::FxHashSet;
use ignore::WalkBuilder;
use std::ffi::OsString;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

pub(super) fn collect_root_type_entries(
    root: &Path,
    scope: &TsConfigDeclarationScope,
    sources: &dyn SourceAccess,
    warnings: &mut Vec<AmbientWarning>,
    files: &mut Vec<PathBuf>,
) {
    let type_roots = scope
        .type_roots()
        .map(|roots| roots.to_vec())
        .unwrap_or_else(|| default_type_roots(scope.config_dir(), root));
    let mut seen: FxHashSet<OsString> = FxHashSet::default();
    for type_root in type_roots {
        if !dir_is_readable(root, &type_root, warnings) {
            continue;
        }
        let walker = WalkBuilder::new(&type_root)
            .max_depth(Some(1))
            .standard_filters(false)
            .follow_links(true)
            .build();
        let mut entries = Vec::new();
        for entry in walker {
            match entry {
                Ok(entry) if entry.depth() > 0 => entries.push(entry),
                Ok(_) => {}
                Err(error) => push_walk_warning(warnings, root, &type_root, error),
            }
        }
        entries.sort_by_key(|entry| entry.file_name().to_os_string());
        for entry in entries {
            let name = entry.file_name().to_os_string();
            let path = entry.path();
            if name.as_encoded_bytes().starts_with(b".")
                || !dir_is_readable(root, path, warnings)
                || !seen.insert(name)
            {
                continue;
            }
            files.extend(resolve_package_type_files(
                root, path, "", sources, warnings,
            ));
        }
    }
}

fn dir_is_readable(root: &Path, path: &Path, warnings: &mut Vec<AmbientWarning>) -> bool {
    match std::fs::metadata(path) {
        Ok(meta) => meta.is_dir(),
        Err(error) if error.kind() == ErrorKind::NotFound => false,
        Err(error) => {
            warnings.push(make_warning(root, path, &format!("cannot read {error}")));
            false
        }
    }
}

pub(super) fn default_type_roots(start_dir: &Path, root: &Path) -> Vec<PathBuf> {
    bounded_ancestors(start_dir, root)
        .into_iter()
        .map(|ancestor| ancestor.join("node_modules").join("@types"))
        .filter(|candidate| candidate.is_dir())
        .collect()
}

fn bounded_ancestors(start_dir: &Path, root: &Path) -> Vec<PathBuf> {
    let norm_start = normalize_path(start_dir);
    let norm_root = normalize_path(root);
    let real_root = std::fs::canonicalize(root).unwrap_or_else(|_| norm_root.clone());
    let bound = if norm_start.starts_with(&norm_root) {
        &norm_root
    } else if norm_start.starts_with(&real_root) {
        &real_root
    } else {
        return Vec::new();
    };
    norm_start
        .ancestors()
        .map(normalize_path)
        .take_while(|ancestor| ancestor.starts_with(bound))
        .collect()
}

/// Ancestors for named package resolution, walking past `root` only when a
/// symlinked package's real path lies outside `root`.
pub(super) fn ancestors_for_lookup(start_dir: &Path, root: &Path) -> Vec<PathBuf> {
    let bounded = bounded_ancestors(start_dir, root);
    if !bounded.is_empty() {
        return bounded;
    }
    normalize_path(start_dir)
        .ancestors()
        .map(normalize_path)
        .collect()
}
