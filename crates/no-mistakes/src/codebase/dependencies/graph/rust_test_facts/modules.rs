use super::manifests::root_source;
use super::syntax::{Parsed, ScopedPath};
use crate::codebase::ts_resolver::normalize_path;
use crate::fx::{fx_map, FxHashMap, PathSet};
use std::path::{Path, PathBuf};

pub(super) type ParsedFile<'a> = (&'a PathBuf, &'a Path, Option<Parsed>);

#[derive(Clone, PartialEq, Eq, Hash)]
pub(super) struct Module<'a> {
    pub(super) file: &'a Path,
    pub(super) inline: Vec<String>,
}

pub(super) struct Modules<'a> {
    pub(super) files: &'a PathSet,
    roots: &'a PathSet,
    parents: FxHashMap<PathBuf, Vec<Module<'a>>>,
    children: FxHashMap<Module<'a>, FxHashMap<&'a str, Option<&'a Path>>>,
    inventory: FxHashMap<&'a Path, (&'a Path, &'a Parsed)>,
}

impl<'a> Module<'a> {
    pub(super) fn root(file: &'a Path) -> Self {
        Self {
            file,
            inline: Vec::new(),
        }
    }
}

impl<'a> Modules<'a> {
    pub(super) fn new(
        parsed: &'a [ParsedFile<'a>],
        files: &'a PathSet,
        roots: &'a PathSet,
    ) -> Self {
        let mut index = Self {
            files,
            roots,
            parents: fx_map(),
            children: fx_map(),
            inventory: fx_map(),
        };
        for (file, owner, source) in parsed {
            let Some(source) = source else { continue };
            index.inventory.insert(file.as_path(), (owner, source));
            for declaration in &source.modules {
                let Some(child) = declared_file(file, owner, declaration, files, roots) else {
                    continue;
                };
                let parent = Module {
                    file,
                    inline: declaration.scope.clone(),
                };
                let nested = index.children.entry(parent.clone()).or_default();
                let name = declaration.name.as_str();
                nested
                    .entry(name)
                    .and_modify(|existing| {
                        if *existing != Some(child) {
                            *existing = None;
                        }
                    })
                    .or_insert(Some(child));
                index
                    .parents
                    .entry(child.to_path_buf())
                    .or_default()
                    .push(parent);
            }
        }
        for parents in index.parents.values_mut() {
            parents.dedup();
        }
        index
    }

    pub(super) fn attachments(&self) -> impl Iterator<Item = (&Path, &Path)> {
        self.parents.iter().flat_map(|(child, parents)| {
            parents.iter().map(|parent| (parent.file, child.as_path()))
        })
    }

    pub(super) fn parent(&self, mut module: Module<'a>) -> Option<Module<'a>> {
        if module.inline.pop().is_some() {
            return Some(module);
        }
        let [parent] = self.parents.get(module.file)?.as_slice() else {
            return None;
        };
        Some(parent.clone())
    }

    pub(super) fn crate_root(&self, file: &'a Path, owner: &Path) -> Option<Module<'a>> {
        let mut module = Module::root(file);
        let mut visited = PathSet::default();
        while visited.insert(module.file.to_path_buf()) {
            let Some(parent) = self.parents.get(module.file) else {
                return root_source(module.file, owner, self.roots)
                    .then(|| Module::root(module.file));
            };
            let [parent] = parent.as_slice() else {
                return None;
            };
            module = parent.clone();
        }
        None
    }

    pub(super) fn owner(&self, file: &Path) -> Option<&'a Path> {
        self.inventory.get(file).map(|(owner, _)| *owner)
    }

    pub(super) fn child(&self, module: &Module<'a>, name: &str) -> Option<Option<Module<'a>>> {
        if let Some(target) = self
            .children
            .get(module)
            .and_then(|children| children.get(name))
        {
            return Some(target.map(Module::root));
        }
        self.inventory.get(module.file).and_then(|(_, parsed)| {
            parsed
                .inline_modules
                .iter()
                .any(|(scope, candidate)| *scope == module.inline && candidate == name)
                .then(|| {
                    let mut child = module.clone();
                    child.inline.push(name.to_owned());
                    Some(child)
                })
        })
    }

    pub(super) fn binding(&self, module: &Module<'a>, name: &str) -> Option<&'a ScopedPath> {
        let (_, parsed) = self.inventory.get(module.file)?;
        let mut bindings = parsed
            .bindings
            .iter()
            .filter(|binding| binding.name == name && binding.path.scope == module.inline);
        let first = bindings.next()?;
        bindings.next().is_none().then_some(&first.path)
    }

    pub(super) fn declares_type(&self, module: &Module<'a>, name: &str) -> bool {
        self.inventory.get(module.file).is_some_and(|(_, parsed)| {
            parsed
                .types
                .iter()
                .any(|(scope, candidate)| *scope == module.inline && candidate == name)
        })
    }
}

fn declared_file<'a>(
    file: &Path,
    owner: &Path,
    declaration: &super::syntax::Module,
    files: &'a PathSet,
    roots: &PathSet,
) -> Option<&'a Path> {
    let parent = file.parent()?;
    let base = if root_source(file, owner, roots)
        || file.file_name().is_some_and(|name| name == "mod.rs")
    {
        parent.to_path_buf()
    } else {
        parent.join(file.file_stem()?)
    };
    let base = base.join(&declaration.directory);
    if let Some(path) = &declaration.path {
        let directory = if declaration.scope.is_empty() {
            parent
        } else {
            &base
        };
        return files
            .get(&normalize_path(&directory.join(path)))
            .map(PathBuf::as_path);
    }
    module_file(&normalize_path(&base.join(&declaration.name)), files)
}

fn module_file<'a>(path: &Path, files: &'a PathSet) -> Option<&'a Path> {
    let first = files.get(&path.with_extension("rs"));
    let second = files.get(&path.join("mod.rs"));
    match (first, second) {
        (Some(file), None) | (None, Some(file)) => Some(file.as_path()),
        _ => None,
    }
}
