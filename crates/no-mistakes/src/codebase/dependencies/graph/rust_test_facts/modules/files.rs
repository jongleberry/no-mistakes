//! Which files a `mod` declaration reads.
use crate::codebase::dependencies::graph::rust_test_facts::syntax::Module;
use crate::codebase::ts_resolver::normalize_path;
use crate::fx::PathSet;
use std::path::{Path, PathBuf};

/// One file a `mod` declaration may stand for.
pub(in super::super) struct DeclaredFile<'a> {
    pub(in super::super) file: &'a Path,
    /// Whether a `path` attribute names it.
    pub(in super::super) by_path: bool,
    /// Whether only a `cfg_attr` names it.
    pub(super) conditional: bool,
    /// Whether only tests compile it.
    pub(in super::super) test_only: bool,
}

/// Every file `declaration` may stand for: the one read without a `cfg_attr`,
/// and, for a plan, each one a `cfg_attr` can name instead.
pub(in super::super) fn declared_files<'a>(
    file: &Path,
    declaration: &Module,
    files: &'a PathSet,
    directory_owned: bool,
    plan_mode: bool,
) -> Vec<DeclaredFile<'a>> {
    let plain = declared_file(file, declaration, files, directory_owned).map(|file| DeclaredFile {
        file,
        by_path: declaration.path.is_some(),
        conditional: false,
        test_only: declaration.test_only,
    });
    let conditional = declaration.conditional_paths.iter().filter(|_| plan_mode);
    let named = conditional.filter_map(|(path, test_only)| {
        let base = module_directory(file, declaration, directory_owned)?;
        Some(DeclaredFile {
            file: named_file(file, declaration, &base, path, files)?,
            by_path: true,
            conditional: true,
            test_only: declaration.test_only || *test_only,
        })
    });
    plain.into_iter().chain(named).collect()
}

pub(in super::super) fn declared_file<'a>(
    file: &Path,
    declaration: &Module,
    files: &'a PathSet,
    directory_owned: bool,
) -> Option<&'a Path> {
    let base = module_directory(file, declaration, directory_owned)?;
    if let Some(path) = &declaration.path {
        return named_file(file, declaration, &base, path, files);
    }
    let [flat, nested] = ordinary_paths(&base, declaration);
    match (files.get(&flat), files.get(&nested)) {
        (Some(file), None) | (None, Some(file)) => Some(file.as_path()),
        _ => None,
    }
}

fn ordinary_paths(base: &Path, declaration: &Module) -> [PathBuf; 2] {
    let stem = normalize_path(&base.join(&declaration.name));
    [stem.with_extension("rs"), stem.join("mod.rs")]
}

/// Keep absent inputs for deletion and rename plans without parsing them.
pub(in super::super) fn record_missing(
    file: &Path,
    declaration: &Module,
    directory_owned: bool,
    inventory: &PathSet,
    inputs: &mut PathSet,
) {
    let Some(base) = module_directory(file, declaration, directory_owned) else {
        return;
    };
    if declaration.path.is_none() {
        let paths = ordinary_paths(&base, declaration);
        if paths.iter().all(|path| !inventory.contains(path)) {
            inputs.extend(paths);
        }
    }
    let conditional = declaration
        .conditional_paths
        .iter()
        .filter_map(|(path, test_only)| (!test_only).then_some(path));
    for path in declaration.path.iter().chain(conditional) {
        if let Some(target) = explicit_mod_path(file, !declaration.scope.is_empty(), &base, path) {
            inputs.insert(target);
        }
    }
}

fn module_directory(file: &Path, declaration: &Module, directory_owned: bool) -> Option<PathBuf> {
    let parent = file.parent()?;
    let base = if directory_owned
        || declaration.source_relative
        || file.file_name().is_some_and(|name| name == "mod.rs")
    {
        parent.to_path_buf()
    } else {
        parent.join(file.file_stem()?)
    };
    Some(base.join(&declaration.directory))
}

/// Resolve the file named by a `#[path = "..."]` attribute on a `mod` item.
/// Outside an inline module, Rust reads the path relative to the declaring
/// file's directory; inside an inline module, relative to that inline
/// module's directory (`inline_base`).
pub(in super::super) fn explicit_mod_path(
    file: &Path,
    in_inline_mod: bool,
    inline_base: &Path,
    explicit: &Path,
) -> Option<PathBuf> {
    let directory = if in_inline_mod {
        inline_base
    } else {
        file.parent()?
    };
    Some(normalize_path(&directory.join(explicit)))
}

/// The file a `path` attribute on `declaration` names.
fn named_file<'a>(
    file: &Path,
    declaration: &Module,
    base: &Path,
    path: &Path,
    files: &'a PathSet,
) -> Option<&'a Path> {
    let resolved = explicit_mod_path(file, !declaration.scope.is_empty(), base, path)?;
    files.get(&resolved).map(PathBuf::as_path)
}
