use super::resolve_globs::{build_glob_use_index, GlobUseIndex};
use super::resolve_helpers::{ChildModMap, FileCrateMap, ParentModMap};
use super::resolve_type_paths::TypeTarget;
use super::types::{RustFileInvocations, RustLocalBinding, RustUseBinding};
use crate::codebase::lang_frontends::native_syntax_gaps::ScopedBindingIndex;
use crate::fx::{fx_map, FxHashMap};
use std::path::{Path, PathBuf};

/// A module: its file and its inline module path in that file.
pub(super) type Module = (PathBuf, Vec<String>);

pub(super) struct RustCallIndex<'a> {
    pub files: &'a FxHashMap<PathBuf, RustFileInvocations>,
    pub file_crates: FileCrateMap,
    pub crate_roots: FxHashMap<String, Option<PathBuf>>,
    pub child_mod_files: ChildModMap,
    pub parent_mod_files: ParentModMap,
    pub locals_by_file: FxHashMap<&'a Path, ScopedBindingIndex<'a, RustLocalBinding>>,
    pub uses_by_file: FxHashMap<&'a Path, ScopedBindingIndex<'a, RustUseBinding>>,
    pub glob_uses_by_file: FxHashMap<&'a Path, GlobUseIndex<'a>>,
    /// What each glob import names, keyed by the address of its binding. A
    /// glob without an entry names something the repository does not show.
    pub glob_targets: FxHashMap<*const RustUseBinding, TypeTarget>,
}

impl<'a> RustCallIndex<'a> {
    pub(super) fn new(
        files: &'a FxHashMap<PathBuf, RustFileInvocations>,
        file_crates: FileCrateMap,
        crate_roots: FxHashMap<String, Option<PathBuf>>,
        child_mod_files: ChildModMap,
        parent_mod_files: ParentModMap,
    ) -> Self {
        let mut locals_by_file = fx_map();
        let mut uses_by_file = fx_map();
        let mut glob_uses_by_file = fx_map();
        for (path, parsed) in files {
            locals_by_file.insert(
                path.as_path(),
                ScopedBindingIndex::build(&parsed.locals, |b| Some((b.block_id, b.name.as_str()))),
            );
            uses_by_file.insert(
                path.as_path(),
                ScopedBindingIndex::build(&parsed.uses, |u| {
                    (!u.is_glob).then_some((u.block_id, u.alias.as_str()))
                }),
            );
            glob_uses_by_file.insert(path.as_path(), build_glob_use_index(parsed));
        }
        let mut index = Self {
            files,
            file_crates,
            crate_roots,
            child_mod_files,
            parent_mod_files,
            locals_by_file,
            uses_by_file,
            glob_uses_by_file,
            glob_targets: fx_map(),
        };
        index.resolve_glob_targets();
        index
    }

    /// The module that `name` names in `module`, by a `mod` item.
    pub(super) fn child_module(
        &self,
        file: &Path,
        mod_path: &[String],
        name: &str,
    ) -> Option<Module> {
        let key = (file.to_path_buf(), mod_path.to_vec(), name.to_string());
        if let Some(child_file) = self.child_mod_files.get(&key) {
            return Some((child_file.clone(), Vec::new()));
        }
        let inline = self
            .files
            .get(file)?
            .inline_mods
            .iter()
            .any(|(parent, child, _)| parent == mod_path && child == name);
        inline.then(|| {
            let mut child_path = mod_path.to_vec();
            child_path.push(name.to_string());
            (file.to_path_buf(), child_path)
        })
    }

    /// Every module that declares this one. A file that several files declare
    /// is a module of each of them.
    pub(super) fn parent_modules(&self, file: &Path, mod_path: &[String]) -> Vec<Module> {
        match mod_path.split_last() {
            Some((_, parent)) => vec![(file.to_path_buf(), parent.to_vec())],
            None => self.parent_mod_files.get(file).cloned().unwrap_or_default(),
        }
    }

    /// The blocks that hold the `use` items of a module.
    pub(super) fn module_blocks(
        &self,
        parsed: &RustFileInvocations,
        mod_path: &[String],
    ) -> Vec<usize> {
        let Some((name, parent)) = mod_path.split_last() else {
            return vec![0];
        };
        parsed
            .inline_mods
            .iter()
            .filter(|(m, n, _)| m == parent && n == name)
            .map(|(_, _, block)| *block)
            .collect()
    }
}
