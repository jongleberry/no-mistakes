use super::resolve_cargo_deps::{PackageDeps, TargetInfo};
use super::resolve_glob_targets::{build_glob_use_index, GlobUseIndex};
use super::resolve_helpers::is_inherent_constructor;
use super::resolve_mod_links::{ChildModMap, FileCrateMap, ParentModMap};
use super::resolve_type_paths::TypeTarget;
use super::types::{RustFileInvocations, RustLocalBinding, RustUseBinding};
use crate::codebase::lang_frontends::native_syntax_gaps::ScopedBindingIndex;
use crate::fx::{fx_map, fx_set, FxHashMap, FxHashSet};
use std::path::{Path, PathBuf};

/// A module: its file and its inline module path in that file.
pub(super) type Module = (PathBuf, Vec<String>);

pub(super) struct RustCallIndex<'a> {
    pub files: &'a FxHashMap<PathBuf, RustFileInvocations>,
    /// An external trait name does not determine which impl runs. Index
    /// possible workspace overrides without claiming a concrete call edge.
    trait_methods: FxHashSet<(&'a str, &'a str)>,
    pub file_crates: FileCrateMap,
    pub packages: FxHashMap<PathBuf, PackageDeps>,
    pub target_info: FxHashMap<PathBuf, TargetInfo>,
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
        packages: FxHashMap<PathBuf, PackageDeps>,
        target_info: FxHashMap<PathBuf, TargetInfo>,
        child_mod_files: ChildModMap,
        parent_mod_files: ParentModMap,
    ) -> Self {
        let mut aliases: FxHashMap<&str, Vec<&str>> = fx_map();
        let mut pending = Vec::new();
        let mut locals_by_file = fx_map();
        let mut uses_by_file = fx_map();
        let mut glob_uses_by_file = fx_map();
        for (path, parsed) in files {
            locals_by_file.insert(
                path.as_path(),
                ScopedBindingIndex::build(&parsed.locals, |b| Some((b.block_id, b.name.as_str()))),
            );
            let uses = ScopedBindingIndex::build(&parsed.uses, |u| {
                (!u.is_glob).then_some((u.block_id, u.alias.as_str()))
            });
            for (alias, target) in &parsed.type_aliases {
                aliases.entry(alias).or_default().push(target);
            }
            for binding in &parsed.uses {
                if let Some(name) = binding
                    .segments
                    .last()
                    .filter(|n| **n != binding.alias && !binding.is_glob)
                {
                    aliases.entry(&binding.alias).or_default().push(name);
                }
            }
            for decl in &parsed.decls {
                let Some(name) = decl.implemented_trait.as_deref() else {
                    continue;
                };
                pending.push((name, decl.name.as_str()));
                // Both From::from and String::from can select a workspace impl.
                if let Some(ty) = decl.owner_type.as_deref() {
                    pending.push((ty.rsplit("::").next().unwrap_or(ty), decl.name.as_str()));
                }
            }
            uses_by_file.insert(path.as_path(), uses);
            glob_uses_by_file.insert(path.as_path(), build_glob_use_index(parsed));
        }
        // Follow possible re-exports across modules, retaining every spelling.
        // Each pair is expanded once, even for cyclic or conflicting aliases.
        let mut trait_methods = fx_set();
        while let Some((owner, method)) = pending.pop() {
            if trait_methods.insert((owner, method)) {
                if let Some(names) = aliases.get(owner) {
                    pending.extend(names.iter().map(|&name| (name, method)));
                }
            }
        }
        let mut index = Self {
            files,
            trait_methods,
            file_crates,
            packages,
            target_info,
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

    pub(super) fn may_dispatch_locally(&self, export: &str) -> bool {
        let mut path = export.rsplit("::");
        let (Some(method), Some(owner)) = (path.next(), path.next()) else {
            return false;
        };
        // Inherent constructors win over same-named trait items.
        !is_inherent_constructor(owner, method) && self.trait_methods.contains(&(owner, method))
    }

    /// Every module that `name` names in `module`, by a `mod` item. More than
    /// one file can appear when `#[cfg]` alternatives share a module name.
    pub(super) fn child_modules(
        &self,
        file: &Path,
        mod_path: &[String],
        name: &str,
    ) -> Vec<Module> {
        let key = (file.to_path_buf(), mod_path.to_vec(), name.to_string());
        let mut found: Vec<Module> = self
            .child_mod_files
            .get(&key)
            .into_iter()
            .flatten()
            .map(|child_file| (child_file.clone(), Vec::new()))
            .collect();
        let inline = self.files.get(file).is_some_and(|parsed| {
            parsed
                .inline_mods
                .iter()
                .any(|(parent, child, _)| parent == mod_path && child == name)
        });
        if inline {
            let mut child_path = mod_path.to_vec();
            child_path.push(name.to_string());
            found.push((file.to_path_buf(), child_path));
        }
        found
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
