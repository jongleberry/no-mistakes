use super::manifests::Package;
use super::modules::{Module, Modules};
use super::syntax::ScopedPath;
use crate::fx::{FxHashMap, FxHashSet};
use std::cell::RefCell;
use std::ops::ControlFlow;
use std::path::{Path, PathBuf};

mod lexical;
mod reexports;
use lexical::LexicalPath;

pub(super) struct Resolver<'a, 'facts> {
    pub(super) modules: &'facts Modules<'a>,
    pub(super) packages: &'facts FxHashMap<PathBuf, Package>,
    pub(super) crate_names: &'facts FxHashMap<&'a str, Vec<&'a Path>>,
    pub(super) dep_aliases: &'facts FxHashMap<(&'a Path, &'a str), &'a Path>,
    pub(super) plan_mode: bool,
    /// Files with an import that the current path went through.
    pub(super) through: RefCell<Vec<&'a Path>>,
    /// Files the path can end in besides the one it resolves to.
    pub(super) targets: RefCell<Vec<&'a Path>>,
    pub(super) searched: RefCell<FxHashSet<(Module<'a>, String)>>,
    pub(super) expanded: RefCell<FxHashSet<reexports::Expansion<'a>>>,
}

impl<'a> Resolver<'a, '_> {
    pub(super) fn resolve(&self, path: &ScopedPath, file: &'a Path) -> Option<Module<'a>> {
        let current = Module {
            file,
            inline: path.scope.clone(),
        };
        self.resolve_path(current, &path.segments, path, 16)
    }

    fn resolve_path(
        &self,
        current: Module<'a>,
        segments: &[String],
        path: &ScopedPath,
        aliases_left: usize,
    ) -> Option<Module<'a>> {
        let (head, rest) = segments.split_first()?;
        if self.is_legacy_import(current.file, head, path) {
            let root = self.modules.crate_root(current.file)?;
            if self.has_local_name(&root, head) {
                return self.resolve_in(root, segments, aliases_left);
            }
        } else {
            if !path.absolute {
                let lexical = LexicalPath {
                    head,
                    rest,
                    segments,
                    path,
                    aliases_left,
                };
                if let ControlFlow::Break(resolved) = self.resolve_lexical(current.clone(), lexical)
                {
                    return resolved;
                }
            }
            if path.import.is_some() {
                if let Some((root, binding)) = self.extern_prelude(current.file, head) {
                    self.pass_through(root.file);
                    return self.resolve_binding(root, binding?, rest, aliases_left);
                }
            }
        }
        self.resolve_crate(current.file, head, rest, aliases_left)
    }

    fn extern_prelude(
        &self,
        file: &'a Path,
        name: &str,
    ) -> Option<(Module<'a>, Option<&'a ScopedPath>)> {
        let root = self.modules.crate_root(file)?;
        let binding = self.modules.extern_alias(&root, name)?;
        Some((root, binding))
    }

    fn resolve_crate(
        &self,
        file: &'a Path,
        head: &str,
        rest: &[String],
        aliases_left: usize,
    ) -> Option<Module<'a>> {
        if let Some(owner) = self.modules.owner(file) {
            if let Some(&target) = self.dep_aliases.get(&(owner, head)) {
                let entry = self.modules.files.get(target)?;
                return self.resolve_in(Module::root(entry), rest, aliases_left);
            }
        }
        let targets = self.crate_names.get(head)?;
        let target = match targets.as_slice() {
            [target] => *target,
            candidates => {
                let owner = self.modules.owner(file)?;
                let own_library = candidates
                    .iter()
                    .copied()
                    .find(|path| self.modules.owner(path) == Some(owner))?;
                let root = self.modules.crate_root(file)?;
                (root.file != own_library).then_some(own_library)?
            }
        };
        let entry = self.modules.files.get(target)?;
        self.resolve_in(Module::root(entry), rest, aliases_left)
    }

    fn has_local_name(&self, module: &Module<'a>, name: &str) -> bool {
        self.modules.child(module, name).is_some()
            || self.modules.binding(module, name).is_some()
            || self.modules.declares_type(module, name)
    }

    fn local_path<'s>(
        &self,
        current: Module<'a>,
        head: &str,
        rest: &'s [String],
        segments: &'s [String],
    ) -> Option<(Module<'a>, &'s [String])> {
        let (module, suffix) = match head {
            "super" => {
                let mut module = self.modules.parent(current)?;
                let mut suffix = rest;
                while let Some((qualifier, remaining)) = suffix.split_first() {
                    if qualifier != "super" {
                        break;
                    }
                    module = self.modules.parent(module)?;
                    suffix = remaining;
                }
                (module, suffix)
            }
            "self" => (current, rest),
            "crate" => {
                let root = self.modules.crate_root(current.file).or_else(|| {
                    if !self.plan_mode {
                        return None;
                    }
                    let lib = self
                        .modules
                        .owner(current.file)
                        .and_then(|owner| self.packages.get(owner)?.library.as_deref())?;
                    Some(Module::root(self.modules.files.get(lib)?.as_path()))
                })?;
                (root, rest)
            }
            _ => (current, segments),
        };
        Some((module, suffix))
    }

    fn resolve_binding(
        &self,
        module: Module<'a>,
        binding: &ScopedPath,
        suffix: &[String],
        aliases_left: usize,
    ) -> Option<Module<'a>> {
        let mut expanded = binding.segments.clone();
        expanded.extend_from_slice(suffix);
        self.resolve_path(module, &expanded, binding, aliases_left.checked_sub(1)?)
    }

    fn resolve_in(
        &self,
        mut module: Module<'a>,
        segments: &[String],
        aliases_left: usize,
    ) -> Option<Module<'a>> {
        for (position, segment) in segments.iter().enumerate() {
            if let Some(child) = self.modules.child(&module, segment) {
                module = child?;
            } else if let Some(binding) = self.modules.binding(&module, segment) {
                // Conditional imports leave the name open, and still decide it.
                self.pass_through(module.file);
                let suffix = &segments[position + 1..];
                let Some(binding) = binding else {
                    self.pass_rivals(&module, segment, suffix, aliases_left);
                    return None;
                };
                return self.resolve_binding(module, binding, suffix, aliases_left);
            } else {
                if !self.holds(&module, segment) {
                    self.through_globs(&module, &segments[position..], aliases_left);
                }
                let resolved =
                    position == segments.len() - 1 || self.modules.declares_type(&module, segment);
                return resolved.then_some(module);
            }
        }
        Some(module)
    }
}
