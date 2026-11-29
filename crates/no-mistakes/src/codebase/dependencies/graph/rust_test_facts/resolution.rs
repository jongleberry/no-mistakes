use super::modules::{Module, Modules};
use super::syntax::ScopedPath;
use crate::fx::FxHashMap;
use std::path::Path;

pub(super) struct Resolver<'a, 'facts> {
    pub(super) modules: &'facts Modules<'a>,
    pub(super) crate_names: &'facts FxHashMap<&'a str, Vec<&'a Path>>,
}

impl<'a> Resolver<'a, '_> {
    pub(super) fn resolve(&self, path: &ScopedPath, file: &'a Path) -> Option<Module<'a>> {
        let current = Module {
            file,
            inline: path.scope.clone(),
        };
        self.resolve_path(current, &path.segments, path.absolute, 16)
    }

    fn resolve_path(
        &self,
        current: Module<'a>,
        segments: &[String],
        absolute: bool,
        aliases_left: usize,
    ) -> Option<Module<'a>> {
        let (head, rest) = segments.split_first()?;
        if !absolute {
            match head.as_str() {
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
                    return self.resolve_in(module, suffix, aliases_left);
                }
                "self" => return self.resolve_in(current, rest, aliases_left),
                "crate" => {
                    let owner = self.modules.owner(current.file)?;
                    let root = self.modules.crate_root(current.file, owner)?;
                    return self.resolve_in(root, rest, aliases_left);
                }
                local
                    if self.modules.child(&current, local).is_some()
                        || self.modules.binding(&current, local).is_some()
                        || self.modules.declares_type(&current, local) =>
                {
                    return self.resolve_in(current, segments, aliases_left);
                }
                _ => {}
            }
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
                let root = self.modules.crate_root(current.file, owner)?;
                (root.file != own_library).then_some(own_library)?
            }
        };
        let entry = self.modules.files.get(target)?;
        self.resolve_in(Module::root(entry), rest, aliases_left)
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
                return self.resolve_path(module, &expanded, binding.absolute, remaining);
            } else {
                let resolved =
                    position == segments.len() - 1 || self.modules.declares_type(&module, segment);
                return resolved.then_some(module);
            }
        }
        Some(module)
    }
}
