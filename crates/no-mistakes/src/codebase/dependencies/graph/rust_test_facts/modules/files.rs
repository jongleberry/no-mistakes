//! Which files a `mod` declaration reads.
use crate::codebase::dependencies::graph::rust_test_facts::syntax::Module;
use crate::codebase::ts_resolver::normalize_path;
use crate::fx::PathSet;
use std::path::{Path, PathBuf};

/// Every file `declaration` may stand for: the one read without a `cfg_attr`,
/// and, for a plan, each one a `cfg_attr` can name instead. Each comes with
/// whether a `path` attribute names it and whether only tests compile it.
pub(in super::super) fn declared_files<'a>(
    file: &Path,
    declaration: &Module,
    files: &'a PathSet,
    directory_owned: bool,
    plan_mode: bool,
) -> Vec<(&'a Path, bool, bool)> {
    let plain = declared_file(file, declaration, files, directory_owned)
        .map(|child| (child, declaration.path.is_some(), declaration.test_only));
    let conditional = declaration.conditional.iter().filter(|_| plan_mode);
    let named = conditional.filter_map(|(path, test_only)| {
        let base = module_directory(file, declaration, directory_owned)?;
        let child = named_file(file, declaration, &base, path, files)?;
        Some((child, true, declaration.test_only || *test_only))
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
    let stem = normalize_path(&base.join(&declaration.name));
    match (
        files.get(&stem.with_extension("rs")),
        files.get(&stem.join("mod.rs")),
    ) {
        (Some(file), None) | (None, Some(file)) => Some(file.as_path()),
        _ => None,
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

/// The file a `path` attribute on `declaration` names.
fn named_file<'a>(
    file: &Path,
    declaration: &Module,
    base: &Path,
    path: &Path,
    files: &'a PathSet,
) -> Option<&'a Path> {
    let directory = if declaration.scope.is_empty() {
        file.parent()?
    } else {
        base
    };
    files
        .get(&normalize_path(&directory.join(path)))
        .map(PathBuf::as_path)
}
