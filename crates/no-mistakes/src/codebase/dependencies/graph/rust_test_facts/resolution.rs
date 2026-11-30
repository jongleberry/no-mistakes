use super::manifests::Package;
use super::modules::{Module, Modules};
use super::syntax::ScopedPath;
use crate::fx::FxHashMap;
use std::path::{Path, PathBuf};

pub(super) struct Resolver<'a, 'facts> {
    pub(super) modules: &'facts Modules<'a>,
    pub(super) packages: &'facts FxHashMap<PathBuf, Package>,
    pub(super) crate_names: &'facts FxHashMap<&'a str, Vec<&'a Path>>,
}

impl<'a> Resolver<'a, '_> {
    pub(super) fn resolve(&self, path: &ScopedPath, file: &'a Path) -> Option<Module<'a>> {
        let current = Module {
            file,
            inline: path.scope.clone(),
        };
        self.resolve_path(current, &path.segments, path.absolute, path.import, 16)
    }

    fn resolve_path(
        &self,
        current: Module<'a>,
        segments: &[String],
        absolute: bool,
        import: Option<bool>,
        aliases_left: usize,
    ) -> Option<Module<'a>> {
        let (head, rest) = segments.split_first()?;
        let legacy_import = import.is_some_and(|import| import || absolute)
            && self
                .modules
                .owner(current.file)
                .and_then(|owner| self.packages.get(owner))
                .is_some_and(|package| package.legacy)
            && !matches!(head.as_str(), "self" | "super" | "crate");
        if legacy_import {
            let root = self.modules.crate_root(current.file)?;
            if self.has_local_name(&root, head) {
                return self.resolve_in(root, segments, aliases_left);
            }
        }
        if !absolute
            && !legacy_import
            && (matches!(head.as_str(), "self" | "super" | "crate")
                || self.has_local_name(&current, head))
        {
            let (module, suffix) = self.local_path(current, head, rest, segments)?;
            return self.resolve_in(module, suffix, aliases_left);
        }
        let targets = self.crate_names.get(head.as_str())?;
        let target = match targets.as_slice() {
            [target] => *target,
            candidates => {
                let owner = self.modules.owner(current.file)?;
                let own_library = candidates
                    .iter()
                    .copied()
                    .find(|path| self.modules.owner(path) == Some(owner))?;
                let root = self.modules.crate_root(current.file)?;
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
            "crate" => (self.modules.crate_root(current.file)?, rest),
            _ => (current, segments),
        };
        Some((module, suffix))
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
                let remaining = aliases_left.checked_sub(1)?;
                let mut expanded = binding.segments.clone();
                expanded.extend_from_slice(&segments[position + 1..]);
                return self.resolve_path(
                    module,
                    &expanded,
                    binding.absolute,
                    binding.import,
                    remaining,
                );
            } else {
                let resolved =
                    position == segments.len() - 1 || self.modules.declares_type(&module, segment);
                return resolved.then_some(module);
            }
        }
        Some(module)
    }
}
