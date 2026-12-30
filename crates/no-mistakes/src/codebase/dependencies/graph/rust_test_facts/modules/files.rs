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
    /// Whether this is an intermediate symlink rather than the final target.
    pub(in super::super) link_alias: bool,
}

pub(in super::super) struct ModuleFiles<'a, 'b> {
    pub(in super::super) inventory: &'a PathSet,
    pub(in super::super) links: Option<&'b super::super::super::LinkedInputs>,
}

impl<'a> ModuleFiles<'a, '_> {
    pub(in super::super) fn get_all(&self, path: &Path) -> Vec<&'a PathBuf> {
        if let Some(found) = self.inventory.get(path) {
            return vec![found];
        }
        self.links
            .map(|links| {
                links
                    .project_targets(path)
                    .into_iter()
                    .filter_map(|t| self.inventory.get(&t))
                    .collect()
            })
            .unwrap_or_default()
    }
    /// Every file `declaration` may stand for: the one read without a `cfg_attr`,
    /// and, for a plan, each one a `cfg_attr` can name instead.
    pub(in super::super) fn declared_files(
        &self,
        file: &Path,
        declaration: &Module,
        directory_owned: bool,
        plan_mode: bool,
    ) -> Vec<DeclaredFile<'a>> {
        let plain = with_link_aliases(
            self.declared_file_targets(file, declaration, directory_owned),
            declaration.path.is_some(),
            false,
            declaration.test_only,
        );
        let conditional = declaration.conditional_paths.iter().filter(|_| plan_mode);
        let named = conditional.flat_map(|(path, test_only)| {
            let Some(base) = module_directory(file, declaration, directory_owned) else {
                return Vec::new();
            };
            with_link_aliases(
                self.named_files(file, declaration, &base, path),
                true,
                true,
                declaration.test_only || *test_only,
            )
        });
        plain.into_iter().chain(named).collect()
    }

    fn declared_file_targets(
        &self,
        file: &Path,
        declaration: &Module,
        directory_owned: bool,
    ) -> Vec<&'a Path> {
        let Some(base) = module_directory(file, declaration, directory_owned) else {
            return Vec::new();
        };
        if let Some(path) = &declaration.path {
            return self.named_files(file, declaration, &base, path);
        }
        let [flat, nested] = ordinary_paths(&base, declaration);
        match (self.get_all(&flat), self.get_all(&nested)) {
            (files, nested) if !files.is_empty() && nested.is_empty() => {
                files.into_iter().map(PathBuf::as_path).collect()
            }
            (files, nested) if files.is_empty() && !nested.is_empty() => {
                nested.into_iter().map(PathBuf::as_path).collect()
            }
            _ => Vec::new(),
        }
    }

    /// The files a `path` attribute on `declaration` names.
    fn named_files(
        &self,
        file: &Path,
        declaration: &Module,
        base: &Path,
        path: &Path,
    ) -> Vec<&'a Path> {
        let Some(resolved) = explicit_mod_path(file, !declaration.scope.is_empty(), base, path)
        else {
            return Vec::new();
        };
        self.get_all(&resolved)
            .into_iter()
            .map(PathBuf::as_path)
            .collect()
    }
}

fn with_link_aliases(
    files: Vec<&Path>,
    by_path: bool,
    conditional: bool,
    test_only: bool,
) -> Vec<DeclaredFile<'_>> {
    let last = files.len().saturating_sub(1);
    files
        .into_iter()
        .enumerate()
        .map(|(i, file)| DeclaredFile {
            file,
            by_path,
            conditional,
            test_only,
            link_alias: i < last,
        })
        .collect()
}

pub(in super::super) fn declared_files<'a>(
    file: &Path,
    declaration: &Module,
    files: &'a PathSet,
    directory_owned: bool,
    plan_mode: bool,
) -> Vec<DeclaredFile<'a>> {
    ModuleFiles {
        inventory: files,
        links: None,
    }
    .declared_files(file, declaration, directory_owned, plan_mode)
}

pub(in super::super) fn declared_file<'a>(
    file: &Path,
    declaration: &Module,
    files: &'a PathSet,
    directory_owned: bool,
) -> Option<&'a Path> {
    ModuleFiles {
        inventory: files,
        links: None,
    }
    .declared_file_targets(file, declaration, directory_owned)
    .into_iter()
    .next()
}

pub(super) fn ordinary_paths(base: &Path, declaration: &Module) -> [PathBuf; 2] {
    let stem = normalize_path(&base.join(&declaration.name));
    [stem.with_extension("rs"), stem.join("mod.rs")]
}

pub(super) fn module_directory(
    file: &Path,
    declaration: &Module,
    directory_owned: bool,
) -> Option<PathBuf> {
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
