//! The modules of every configured target, with the names each one holds.
//! A file mounted by several targets, or by two conditional declarations, has
//! one module for each. An included file adds its names to the including module.
use super::super::syntax::{DeclKind, GlobUse, Parsed, ScopedPath, Visible};
use super::super::{modules::declared_file, OrdinaryWorkspace};
use super::ExternalPaths;
use crate::codebase::ts_resolver::normalize_path;
use crate::fx::{fx_map, FxHashMap, PathSet};
use std::path::{Path, PathBuf};

pub(super) enum Entry<'a> {
    Module(Visible),
    Item(&'a Path, Visible),
    Macro(&'a Path, Visible),
    Import(&'a Path, &'a ScopedPath, Visible),
}

pub(super) struct Glob<'a> {
    pub(super) module: usize,
    pub(super) file: &'a Path,
    pub(super) declared: &'a GlobUse,
    pub(super) targets: Vec<usize>,
}

pub(super) struct Node<'a> {
    pub(super) file: &'a Path,
    pub(super) parent: Option<usize>,
    pub(super) target: usize,
    pub(super) depth: usize,
    pub(super) children: FxHashMap<&'a str, Vec<usize>>,
    pub(super) names: FxHashMap<&'a str, Vec<Entry<'a>>>,
    pub(super) globs: Vec<usize>,
}

pub(super) struct Target<'a> {
    pub(super) root: usize,
    pub(super) package: &'a Path,
    pub(super) build: bool,
}

pub(super) struct Names<'a> {
    pub(super) workspace: &'a OrdinaryWorkspace,
    pub(super) parsed: FxHashMap<&'a Path, &'a Parsed>,
    pub(super) nodes: Vec<Node<'a>>,
    pub(super) globs: Vec<Glob<'a>>,
    pub(super) targets: Vec<Target<'a>>,
    pub(super) libraries: FxHashMap<&'a Path, usize>,
    pub(super) mounts: FxHashMap<&'a Path, FxHashMap<Vec<String>, Vec<usize>>>,
    inventory: &'a PathSet,
}

impl<'a> Names<'a> {
    pub(super) fn new(
        workspace: &'a OrdinaryWorkspace,
        files: &'a [(PathBuf, ExternalPaths)],
        inventory: &'a PathSet,
    ) -> Self {
        let parsed = files
            .iter()
            .filter_map(|(path, links)| Some((path.as_path(), links.parsed()?)))
            .collect();
        let mut names = Self {
            workspace,
            parsed,
            nodes: Vec::new(),
            globs: Vec::new(),
            targets: Vec::new(),
            libraries: fx_map(),
            mounts: fx_map(),
            inventory,
        };
        let builds = workspace.packages.values();
        let mut roots: Vec<_> = builds
            .filter_map(|package| Some((package.build_script.as_deref()?, true)))
            .chain(workspace.target_roots.iter().map(|p| (p.as_path(), false)))
            .filter_map(|(file, build)| Some((file, workspace.owner_dir(file)?, build)))
            .collect();
        roots.sort();
        for (file, package, build) in roots {
            let root = names.node(file, None, names.targets.len());
            if workspace.packages[package].library.as_deref() == Some(file) {
                names.libraries.insert(package, root);
            }
            names.targets.push(Target {
                root,
                package,
                build,
            });
            names.mount(file, root, true, &mut Vec::new());
        }
        names
    }

    fn node(&mut self, file: &'a Path, parent: Option<usize>, target: usize) -> usize {
        self.nodes.push(Node {
            file,
            parent,
            target,
            depth: parent.map_or(0, |parent| self.nodes[parent].depth + 1),
            children: fx_map(),
            names: fx_map(),
            globs: Vec::new(),
        });
        self.nodes.len() - 1
    }

    fn child(&mut self, file: &'a Path, parent: usize, name: &'a str) -> usize {
        let child = self.node(file, Some(parent), self.nodes[parent].target);
        let children = self.nodes[parent].children.entry(name).or_default();
        children.push(child);
        child
    }

    fn mount(&mut self, file: &'a Path, node: usize, owned: bool, above: &mut Vec<&'a Path>) {
        let Some(&parsed) = self.parsed.get(file).filter(|_| !above.contains(&file)) else {
            return;
        };
        above.push(file);
        let mut scopes = fx_map();
        scopes.insert(Vec::new(), node);
        for (scope, name) in &parsed.inline_modules {
            let mut inner = scope.clone();
            inner.push(name.clone());
            // Conditional copies of one inline module share a scope in the file.
            if !scopes.contains_key(&inner) {
                let child = self.child(file, scopes[scope], name);
                scopes.insert(inner, child);
            }
        }
        self.declare(file, parsed, &scopes);
        for module in &parsed.modules {
            if let Some(path) = declared_file(file, module, self.inventory, owned) {
                let child = self.child(path, scopes[&module.scope], &module.name);
                self.mount(path, child, module.path.is_some(), above);
            }
        }
        let directory = file.parent().unwrap_or(file);
        for include in parsed.includes.iter().filter(|include| !include.in_block) {
            let base = match self.workspace.owner_dir(file) {
                Some(package) if include.manifest_relative => package,
                _ => directory,
            };
            // Child modules of a fragment sit beside the fragment.
            if let Some(path) = self
                .inventory
                .get(&normalize_path(&base.join(&include.path)))
            {
                self.mount(path, scopes[&include.scope], true, above);
            }
        }
        above.pop();
        let mounts = self.mounts.entry(file).or_default();
        for (scope, node) in scopes {
            mounts.entry(scope).or_default().push(node);
        }
    }

    fn declare(
        &mut self,
        file: &'a Path,
        parsed: &'a Parsed,
        scopes: &FxHashMap<Vec<String>, usize>,
    ) {
        for decl in &parsed.decls {
            let node = scopes[&decl.scope];
            let entry = match decl.kind {
                DeclKind::Module => Entry::Module(decl.visible),
                DeclKind::Item => Entry::Item(file, decl.visible),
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
    fn add(&mut self, name: &'a str, entry: Entry<'a>) {
        self.names.entry(name).or_default().push(entry);
    }
}
