use super::{modules, Found, Kind, Trace};
use crate::codebase::dependencies::graph::rust_test_facts::syntax::{Decl, ScopedPath};
use std::path::Path;

impl<'a> Trace<'_, 'a> {
    /// `None` when no module, import or crate explains the first name.
    pub(super) fn resolve(
        &mut self,
        node: usize,
        file: &'a Path,
        path: &ScopedPath,
        kind: Kind,
    ) -> Option<Vec<Found<'a>>> {
        let nodes = &self.names.nodes;
        let (_, rest) = path.segments.split_first()?;
        // Only an item or a module can hold the next name.
        let kind_of = |last: bool| if last { kind } else { Kind::Other };
        let mut found = self.resolve_head(node, file, path, kind, rest.is_empty())?;
        for (index, name) in rest.iter().enumerate() {
            let kind = kind_of(index + 1 == rest.len());
            let mut next = Vec::new();
            for step in found {
                match step {
                    // An associated item or a variant belongs to its type.
                    Found::Item(type_file, type_name) => {
                        super::assoc::collect_assoc_member(self, type_file, type_name, name);
                        next.push(step);
                    }
                    Found::Module(node) if name == "super" => {
                        next.extend(nodes[node].parent.map(Found::Module));
                    }
                    Found::Module(node) => {
                        match self.lookup(node, name, kind, None, &mut Vec::new()) {
                            Some(hits) => next.extend(hits),
                            // The path names this module, whatever declares the rest.
                            None => {
                                self.files.push(nodes[node].file);
                                self.lost.insert(name.to_owned());
                            }
                        }
                    }
                }
            }
            found = next;
        }
        Some(found)
    }

    fn resolve_head(
        &mut self,
        node: usize,
        file: &'a Path,
        path: &ScopedPath,
        kind: Kind,
        single_seg: bool,
    ) -> Option<Vec<Found<'a>>> {
        let head = path.segments[0].as_str();
        let head_kind = if single_seg { kind } else { Kind::Other };
        let nodes = &self.names.nodes;
        let target = &self.names.targets[nodes[node].target];
        let legacy_use = target.legacy_edition && path.import == Some(true);
        if path.absolute {
            return if target.legacy_edition && path.import.is_some() {
                self.crate_or_external(node, target.root, head, head_kind)
            } else {
                self.external(node, head)
            };
        }
        match head {
            "crate" => Some(vec![Found::Module(target.root)]),
            "self" => Some(vec![Found::Module(node)]),
            "super" => Some(vec![Found::Module(nodes[node].parent?)]),
            _ => match self.in_blocks(node, file, path, head_kind) {
                Some(found) => Some(found),
                None if legacy_use => self.crate_or_external(node, target.root, head, head_kind),
                None => match self.lookup(node, head, head_kind, None, &mut Vec::new()) {
                    Some(found) => Some(found),
                    None if path.import == Some(false) && single_seg => None,
                    None => self.external(node, head),
                },
            },
        }
    }

    fn crate_or_external(
        &mut self,
        node: usize,
        root: usize,
        head: &str,
        head_kind: Kind,
    ) -> Option<Vec<Found<'a>>> {
        match self.lookup(root, head, head_kind, None, &mut Vec::new()) {
            Some(found) => Some(found),
            None => self.external(node, head),
        }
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
        path: &ScopedPath,
        kind: Kind,
    ) -> Option<Vec<Found<'a>>> {
        let parsed = self.names.parsed[file];
        let name = path.segments[0].as_str();
        let mut next = path.block;
        while let Some(index) = next {
            let block = &parsed.blocks[index];
            let declares = |decl: &Decl| decl.name == name && kind.fits(decl.kind.is_macro());
            if block.decls.iter().any(declares) {
                if kind == Kind::Other && path.segments.len() > 1 {
                    for (alias, target) in &parsed.type_aliases {
                        if alias == name && target.block == Some(index) && !self.is_open(target) {
                            return Some(self.follow(node, file, target, Kind::Other));
                        }
                    }
                }
                return Some(Vec::new());
            }
            let mut imported = None;
            for import in block.bindings.iter().filter(|b| b.name == name) {
                if !self.is_open(&import.path) {
                    if let Some(found) = self.import(node, file, &import.path, kind) {
                        imported.get_or_insert_with(Vec::new).extend(found);
                    }
                }
            }
            if imported.is_some() {
                return imported;
            }
            for glob in &block.globs {
                if self.is_open(&glob.path) {
                    continue;
                }
                let (files_len, hops_len) = (self.files.len(), self.hops.len());
                let targets = self.follow(node, file, &glob.path, Kind::Any);
                super::assoc::truncate_trace(self, files_len, hops_len);
                for target in modules(&targets) {
                    let found = self.lookup(target, name, kind, Some(node), &mut Vec::new());
                    if found.is_some() {
                        return found;
                    }
                }
            }
            next = block.parent;
        }
        None
    }

    pub(super) fn is_open(&self, path: &ScopedPath) -> bool {
        super::assoc::is_open_path(self, path)
    }

    fn follow(
        &mut self,
        node: usize,
        file: &'a Path,
        path: &'a ScopedPath,
        kind: Kind,
    ) -> Vec<Found<'a>> {
        super::assoc::follow_path(self, node, file, path, kind)
    }

    /// What an import brings in, or `None` when it brings in only the other
    /// kind of name. An import that leads nowhere known can bring in any kind.
    pub(super) fn import(
        &mut self,
        node: usize,
        file: &'a Path,
        path: &'a ScopedPath,
        kind: Kind,
    ) -> Option<Vec<Found<'a>>> {
        super::assoc::import_path(self, node, file, path, kind)
    }
}
