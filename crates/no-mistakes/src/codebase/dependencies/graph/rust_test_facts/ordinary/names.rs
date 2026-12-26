//! The modules of every configured target, with the names each one holds.
//! A file mounted by several targets, or by two conditional declarations, has
//! one module for each. An included file adds its names to the including module.
use super::super::syntax::{GlobUse, Parsed, ScopedPath, Visible};
use super::super::{modules::declared_files, OrdinaryWorkspace};
use super::borrowed::TakenFiles;
use super::ExternalPaths;
use crate::codebase::ts_resolver::normalize_path;
use crate::fx::{fx_map, FxHashMap, PathSet};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

mod declare;
mod taken;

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

pub(super) type PathModules = BTreeMap<PathBuf, BTreeMap<String, BTreeSet<PathBuf>>>;

pub(super) struct Names<'a> {
    pub(super) path_modules: PathModules,
    pub(super) workspace: &'a OrdinaryWorkspace,
    pub(super) parsed: FxHashMap<&'a Path, &'a Parsed>,
    pub(super) nodes: Vec<Node<'a>>,
    pub(super) globs: Vec<Glob<'a>>,
    pub(super) targets: Vec<Target<'a>>,
    pub(super) libraries: FxHashMap<&'a Path, usize>,
    pub(super) mounts: FxHashMap<&'a Path, FxHashMap<Vec<String>, Vec<usize>>>,
    inventory: &'a PathSet,
    taken: &'a TakenFiles,
}

impl<'a> Names<'a> {
    pub(super) fn new(
        workspace: &'a OrdinaryWorkspace,
        files: &'a [(PathBuf, ExternalPaths)],
        inventory: &'a PathSet,
        taken: &'a TakenFiles,
    ) -> Self {
        let parsed = files
            .iter()
            .filter_map(|(path, links)| Some((path.as_path(), links.parsed()?)))
            .collect();
        let mut names = Self {
            path_modules: BTreeMap::new(),
            workspace,
            parsed,
            nodes: Vec::new(),
            globs: Vec::new(),
            targets: Vec::new(),
            libraries: fx_map(),
            mounts: fx_map(),
            inventory,
            taken,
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

    pub(super) fn target_of(&self, node: usize) -> &Target<'a> {
        &self.targets[self.nodes[node].target]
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
            for declared in declared_files(file, module, self.inventory, owned, true) {
                // Only this mounting context knows which directory owns inline children.
                if declared.by_path {
                    let mut parts = module.scope.clone();
                    parts.push(module.name.clone());
                    self.path_modules
                        .entry(file.to_owned())
                        .or_default()
                        .entry(parts.join("."))
                        .or_default()
                        .insert(declared.file.to_owned());
                }
                let child = self.child(declared.file, scopes[&module.scope], &module.name);
                self.mount(declared.file, child, declared.by_path, above);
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
        self.mount_taken(file, &scopes, owned, above);
        above.pop();
        let mounts = self.mounts.entry(file).or_default();
        for (scope, node) in scopes {
            mounts.entry(scope).or_default().push(node);
        }
    }
}
