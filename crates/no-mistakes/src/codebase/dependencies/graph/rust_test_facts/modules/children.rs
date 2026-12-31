//! What a module name stands for. One name has several files when `cfg` picks
//! between them.
use super::{Module, Modules};
use crate::fx::{fx_map, FxHashMap};
use std::path::Path;

/// The sources each module name may stand for.
pub(super) type Sources<'a> = FxHashMap<&'a str, Vec<Module<'a>>>;

/// The files one module name may stand for.
#[derive(Default)]
pub(super) struct ChildFiles<'a> {
    /// Files a declaration reads when no `cfg_attr` changes its path.
    plain: Vec<&'a Path>,
    /// Files that a `cfg_attr` path names.
    conditional: Vec<&'a Path>,
}

impl<'a> ChildFiles<'a> {
    pub(super) fn all(&self) -> impl Iterator<Item = &'a Path> + '_ {
        self.plain.iter().chain(&self.conditional).copied()
    }

    pub(super) fn add(&mut self, file: &'a Path, conditional: bool) {
        let files = if conditional {
            &mut self.conditional
        } else {
            &mut self.plain
        };
        if !files.contains(&file) {
            files.push(file);
        }
    }

    /// The one file a path through the name leads to: the default file, or the
    /// only one there is. Two declarations of one name leave it open.
    fn resolved(&self) -> Option<&'a Path> {
        match (self.plain.as_slice(), self.conditional.as_slice()) {
            ([file], _) | ([], [file]) => Some(file),
            _ => None,
        }
    }
}

impl Module<'_> {
    fn inside(&self, name: &str) -> Self {
        let mut child = self.clone();
        child.inline.push(name.to_owned());
        child
    }
}

impl<'a> Modules<'a> {
    /// The files that `module` includes, also through one another. What they
    /// declare is a part of `module`.
    fn included(&self, module: &Module<'a>) -> Vec<Module<'a>> {
        let mut found: Vec<Module<'a>> = Vec::new();
        let mut includer = Some(module.clone());
        let mut next = 0;
        while let Some(current) = includer {
            let files = self.includes_by_module.get(&current);
            for file in files.into_iter().flatten() {
                let part = Module::root(file);
                if part != *module && !found.contains(&part) {
                    found.push(part);
                }
            }
            includer = found.get(next).cloned();
            next += 1;
        }
        found
    }

    /// The places that can declare a child of `module`, itself first.
    pub(super) fn parts(&self, module: &Module<'a>) -> impl Iterator<Item = Module<'a>> {
        [module.clone()].into_iter().chain(self.included(module))
    }

    fn declared(&self, module: &Module<'a>, name: &str) -> Option<&ChildFiles<'a>> {
        self.children.get(module)?.get(name)
    }

    /// What `name` stands for in `module`. A declaration in the file itself
    /// comes before one in a file it includes.
    pub(in super::super) fn child(
        &self,
        module: &Module<'a>,
        name: &str,
    ) -> Option<Option<Module<'a>>> {
        let files = self.declared(module, name).or_else(|| {
            let included = self.includes_by_module.get(module)?;
            let mut parts = included.iter().map(|file| Module::root(file));
            parts.find_map(|part| self.declared(&part, name))
        });
        if let Some(files) = files {
            return Some(files.resolved().map(Module::root));
        }
        self.inline_child(module, name).map(Some)
    }

    fn inline_child(&self, module: &Module<'a>, name: &str) -> Option<Module<'a>> {
        let (_, parsed) = self.inventory.get(module.file)?;
        parsed
            .inline_modules
            .iter()
            .any(|(scope, candidate)| *scope == module.inline && candidate == name)
            .then(|| module.inside(name))
    }

    /// Every source of each module name, also those in included files. A path
    /// asks for them at each step, so they are listed once.
    pub(super) fn child_sources(&self) -> FxHashMap<Module<'a>, Sources<'a>> {
        let mut found = fx_map();
        for module in self.children.keys().chain(self.includes_by_module.keys()) {
            if found.contains_key(module) {
                continue;
            }
            let mut names: Sources<'a> = fx_map();
            let mut add = |name: &'a str, source: Module<'a>| {
                let sources = names.entry(name).or_default();
                if !sources.contains(&source) {
                    sources.push(source);
                }
            };
            for part in self.parts(module) {
                for (name, files) in self.children.get(&part).into_iter().flatten() {
                    let files = files.plain.iter().chain(&files.conditional);
                    files.for_each(|file| add(name, Module::root(file)));
                }
                let parsed = self.inventory.get(part.file).map(|(_, parsed)| *parsed);
                let inline = parsed.into_iter().flat_map(|p| &p.inline_modules);
                for (_, name) in inline.filter(|(scope, _)| *scope == part.inline) {
                    add(name, part.inside(name));
                }
            }
            // One source is a rival only when `child` does not find it.
            let includes = self.includes_by_module.contains_key(module);
            names.retain(|_, sources| sources.len() > 1 || includes);
            if !names.is_empty() {
                found.insert(module.clone(), names);
            }
        }
        found
    }

    /// What another build takes for the module `name`, besides what
    /// [`Self::child`] gives: another file, or a module written inline. The
    /// name can also be an import then, so this never settles what it is.
    pub(in super::super) fn rival_children(
        &self,
        module: &Module<'a>,
        name: &str,
    ) -> Vec<Module<'a>> {
        let sources = self.sources.get(module).and_then(|names| names.get(name));
        let Some(sources) = sources else {
            return Vec::new();
        };
        let chosen = self.child(module, name).flatten();
        let rivals = sources
            .iter()
            .filter(|source| chosen.as_ref() != Some(source));
        rivals.cloned().collect()
    }

    /// Files that only a test build takes for a module that has another source
    /// in the product.
    pub(in super::super) fn stand_ins(&self) -> impl Iterator<Item = &'a Path> + '_ {
        let modules = self.children.keys().chain(self.includes_by_module.keys());
        modules.flat_map(|module| {
            let parts: Vec<_> = self.parts(module).collect();
            let links = |part: &Module<'a>| {
                let links = self.child_file_links(part.file).iter();
                let inline = part.inline.clone();
                links.filter(move |(scope, _, _, _, _)| *scope == inline)
            };
            let links: Vec<_> = parts.iter().flat_map(links).collect();
            let replaced = |name: &str| {
                let inline = |part| self.inline_child(part, name).is_some();
                links.iter().any(|(_, n, _, test, _)| !test && *n == name)
                    || parts.iter().any(inline)
            };
            let tests = links.iter().filter(|link| link.3 && replaced(link.1));
            tests.map(|link| link.2).collect::<Vec<_>>()
        })
    }
}
