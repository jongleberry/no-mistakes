//! Mounts the files that macros and computed paths take, so that `crate::` in
//! them means the package that compiles them.
use super::super::super::syntax::Visible;
use super::super::borrowed::Taken;
use super::{Entry, Names};
use crate::fx::FxHashMap;
use std::path::Path;

impl<'a> Names<'a> {
    pub(super) fn mount_taken(
        &mut self,
        file: &'a Path,
        scopes: &FxHashMap<Vec<String>, usize>,
        owned: bool,
        above: &mut Vec<&'a Path>,
    ) {
        let taken = self.taken.get(file).into_iter().flatten();
        for taken in taken.filter(|taken| taken.start.is_none_or(|start| start == owned)) {
            let listed = self.parsed.get_key_value(taken.file.as_path());
            let module = scopes.get(&taken.spot.scope);
            if let (Some((&path, _)), Some(&module)) = (listed, module) {
                self.take(path, (file, module), taken, above);
            }
        }
    }

    fn take(
        &mut self,
        path: &'a Path,
        (from, mut module): (&'a Path, usize),
        taken: &'a Taken,
        above: &mut Vec<&'a Path>,
    ) {
        for name in &taken.spot.below {
            module = self.declared_child(from, module, name);
        }
        let node = match &taken.child {
            None => module,
            // No path from outside leads into a function, and not every macro
            // says what it calls the module.
            Some(name) if taken.spot.in_block || name.is_empty() => {
                self.node(path, Some(module), self.nodes[module].target)
            }
            Some(name) => self.declared_child(path, module, name),
        };
        self.mount(path, node, taken.owned, above);
    }

    /// The module `name` that `file` holds. Tokens do not say who can see it.
    fn declared_child(&mut self, file: &'a Path, parent: usize, name: &'a str) -> usize {
        let children = self.nodes[parent].children.get(name);
        let mut children = children.into_iter().flatten();
        if let Some(&child) = children.find(|&&child| self.nodes[child].file == file) {
            return child;
        }
        let names = self.nodes[parent].names.get(name);
        let mut names = names.into_iter().flatten();
        if !names.any(|entry| matches!(entry, Entry::Module(_))) {
            self.nodes[parent].add(name, Entry::Module(Visible::Everywhere));
        }
        self.child(file, parent, name)
    }
}
