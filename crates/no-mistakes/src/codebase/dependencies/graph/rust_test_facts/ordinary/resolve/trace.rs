use super::super::names::{Entry, Names};
use super::{modules, Found, Trace};
use crate::codebase::dependencies::graph::rust_test_facts::syntax::{ScopedPath, Visible};
use std::path::Path;

impl Names<'_> {
    /// Whether code in the module `from` can see a name declared in `owner`.
    fn sees(&self, from: usize, owner: usize, visible: Visible) -> bool {
        let up = match visible {
            Visible::Everywhere => return true,
            Visible::Up(count) => count,
            Visible::Depth(depth) => self.nodes[owner].depth.saturating_sub(depth),
        };
        let above = |node: usize| std::iter::successors(Some(node), |&n| self.nodes[n].parent);
        above(owner)
            .nth(up)
            .is_some_and(|limit| above(from).any(|node| node == limit))
    }
}

impl<'a> Trace<'_, 'a> {
    /// `None` when no module, import or crate explains the first name.
    pub(super) fn resolve(
        &mut self,
        node: usize,
        file: &'a Path,
        path: &'a ScopedPath,
    ) -> Option<Vec<Found<'a>>> {
        let nodes = &self.names.nodes;
        let (head, rest) = path.segments.split_first()?;
        let single = path.import == Some(false) && rest.is_empty();
        let mut found = match head.as_str() {
            _ if path.absolute => self.external(node, head)?,
            "crate" => vec![Found::Module(self.names.targets[nodes[node].target].root)],
            "self" => vec![Found::Module(node)],
            "super" => vec![Found::Module(nodes[node].parent?)],
            _ => match self.in_blocks(node, file, path, head) {
                Some(found) => found,
                None => match self.lookup(node, head, None, &mut Vec::new()) {
                    Some(found) => found,
                    None if single => return None,
                    None => self.external(node, head)?,
                },
            },
        };
        for name in rest {
            let mut next = Vec::new();
            for step in found {
                match step {
                    // An associated item or a variant belongs to its type.
                    Found::Item(_) => next.push(step),
                    Found::Module(node) if name == "super" => {
                        next.extend(nodes[node].parent.map(Found::Module));
                    }
                    Found::Module(node) => {
                        match self.lookup(node, name, None, &mut Vec::new()) {
                            Some(hits) => next.extend(hits),
                            // The path names this module, whatever declares the rest.
                            None => {
                                self.files.insert(nodes[node].file);
                            }
                        }
                    }
                }
            }
            found = next;
        }
        Some(found)
    }

    fn external(&self, node: usize, name: &str) -> Option<Vec<Found<'a>>> {
        let target = &self.names.targets[self.names.nodes[node].target];
        let package = &self.names.workspace.packages[target.package];
        let aliases = if target.build {
            &package.build_dep_aliases
        } else {
            &package.dep_aliases
        };
        let own = !target.build && package.library_name == name;
        let directory = match aliases.get(name) {
            Some(directory) => directory.as_path(),
            None => own.then_some(target.package)?,
        };
        let library = *self.names.libraries.get(directory)?;
        Some(vec![Found::Module(library)])
    }

    // Items and imports of an enclosing block hide the names of the module.
    fn in_blocks(
        &mut self,
        node: usize,
        file: &'a Path,
        path: &'a ScopedPath,
        name: &str,
    ) -> Option<Vec<Found<'a>>> {
        let parsed = self.names.parsed[file];
        let mut next = path.block;
        while let Some(index) = next {
            let block = &parsed.blocks[index];
            if block.decls.iter().any(|decl| decl.name == name) {
                return Some(Vec::new());
            }
            let mut imported = None;
            for import in block.bindings.iter().filter(|b| b.name == name) {
                if !self.is_open(&import.path) {
                    let found = self.follow(node, file, &import.path);
                    imported.get_or_insert_with(Vec::new).extend(found);
                }
            }
            if imported.is_some() {
                return imported;
            }
            for glob in &block.globs {
                if self.is_open(&glob.path) {
                    continue;
                }
                let hops = std::mem::take(&mut self.files);
                let targets = self.follow(node, file, &glob.path);
                self.files = hops;
                for target in modules(&targets) {
                    let found = self.lookup(target, name, Some(node), &mut Vec::new());
                    if found.is_some() {
                        return found;
                    }
                }
            }
            next = block.parent;
        }
        None
    }

    fn is_open(&self, path: &ScopedPath) -> bool {
        self.open.iter().any(|open| std::ptr::eq(*open, path))
    }

    fn follow(&mut self, node: usize, file: &'a Path, path: &'a ScopedPath) -> Vec<Found<'a>> {
        self.open.push(path);
        let found = self.resolve(node, file, path).unwrap_or_default();
        self.open.pop();
        found
    }

    /// Everything `name` can mean in a module, or `None` if the module does not
    /// hold it. Repeated names exist only under exclusive conditions or in
    /// separate namespaces, so each one is a real declaration.
    fn lookup(
        &mut self,
        node: usize,
        name: &str,
        importer: Option<usize>,
        seen: &mut Vec<usize>,
    ) -> Option<Vec<Found<'a>>> {
        let names = self.names;
        let module = &names.nodes[node];
        let visible_here = |visible| importer.is_none_or(|from| names.sees(from, node, visible));
        let mut known = false;
        let mut found = Vec::new();
        for entry in module.names.get(name).into_iter().flatten() {
            match *entry {
                Entry::Module(visible) if visible_here(visible) => {
                    let children = module.children.get(name).into_iter().flatten();
                    found.extend(children.map(|&child| Found::Module(child)));
                }
                Entry::Item(file, visible) if visible_here(visible) => {
                    self.files.insert(file);
                    found.push(Found::Item(file));
                }
                Entry::Import(file, path, visible)
                    if visible_here(visible) && !self.is_open(path) =>
                {
                    self.files.insert(file);
                    found.extend(self.follow(node, file, path));
                }
                _ => continue,
            }
            known = true;
        }
        if !known && !seen.contains(&node) {
            seen.push(node);
            for &index in &module.globs {
                let glob = &names.globs[index];
                if !visible_here(glob.declared.visible) {
                    continue;
                }
                for &target in &glob.targets {
                    if let Some(hits) = self.lookup(target, name, Some(node), seen) {
                        self.files.insert(glob.file);
                        found.extend(hits);
                        known = true;
                    }
                }
            }
        }
        known.then_some(found)
    }
}
