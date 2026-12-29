//! What each module holds.
use super::super::super::syntax::{DeclKind, Parsed, Visible};
use super::{Entry, Glob, Names, Node};
use crate::fx::FxHashMap;
use std::path::Path;

impl<'a> Names<'a> {
    pub(super) fn declare(
        &mut self,
        file: &'a Path,
        parsed: &'a Parsed,
        scopes: &FxHashMap<Vec<String>, usize>,
    ) {
        for decl in &parsed.decls {
            let node = scopes[&decl.scope];
            let entry = match decl.kind {
                DeclKind::Value => Entry::Value(file, decl.visible),
                DeclKind::Module => Entry::Module(decl.visible),
                DeclKind::Item | DeclKind::Concrete => Entry::Item(file, decl.visible),
                DeclKind::Macro | DeclKind::ExportedMacro => Entry::Macro(file, decl.visible),
            };
            self.nodes[node].add(&decl.name, entry);
            if decl.kind == DeclKind::ExportedMacro {
                let root = self.targets[self.nodes[node].target].root;
                self.nodes[root].add(&decl.name, Entry::Macro(file, Visible::Everywhere));
            }
        }
        for binding in &parsed.bindings {
            let entry = Entry::Import(file, &binding.path, binding.visible);
            self.nodes[scopes[&binding.path.scope]].add(&binding.name, entry);
        }
        for declared in &parsed.globs {
            let module = scopes[&declared.path.scope];
            self.nodes[module].globs.push(self.globs.len());
            self.globs.push(Glob {
                module,
                file,
                declared,
                targets: Vec::new(),
            });
        }
    }
}

impl<'a> Node<'a> {
    pub(super) fn add(&mut self, name: &'a str, entry: Entry<'a>) {
        self.names.entry(name).or_default().push(entry);
    }
}
