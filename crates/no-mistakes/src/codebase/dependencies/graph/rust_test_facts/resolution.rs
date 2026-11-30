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
        let package = self
            .modules
            .owner(current.file)
            .and_then(|owner| self.packages.get(owner));
        let legacy_import = path.import.is_some_and(|import| import || path.absolute)
            && package.is_some_and(|package| {
                package.legacy(|| self.modules.crate_root(current.file).map(|root| root.file))
            })
            && !matches!(head.as_str(), "self" | "super" | "crate");
        if legacy_import {
            let root = self.modules.crate_root(current.file)?;
            if self.has_local_name(&root, head) {
                return self.resolve_in(root, segments, aliases_left);
            }
        }
        if !path.absolute && !legacy_import {
            if let Some(binding) = self.modules.block_binding(&current, path.block, head) {
                let binding = binding?;
                if !std::ptr::eq(path, binding) {
                    return self.resolve_binding(current, binding, rest, aliases_left);
                }
            }
            if matches!(head.as_str(), "self" | "super" | "crate")
                || self.has_local_name(&current, head)
            {
                let (module, suffix) = self.local_path(current, head, rest, segments)?;
                return self.resolve_in(module, suffix, aliases_left);
            }
        }
        if path.import.is_some() && !legacy_import {
            if let Some((root, binding)) = self.extern_prelude(current.file, head) {
                return self.resolve_binding(root, binding?, rest, aliases_left);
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
            "crate" => (self.modules.crate_root(current.file)?, rest),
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
                return self.resolve_binding(
                    module,
                    binding?,
                    &segments[position + 1..],
                    aliases_left,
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
