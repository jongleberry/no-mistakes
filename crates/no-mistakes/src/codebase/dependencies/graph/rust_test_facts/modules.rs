use super::syntax::Parsed;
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
    parents: FxHashMap<PathBuf, Vec<Module<'a>>>,
    children: FxHashMap<Module<'a>, FxHashMap<&'a str, Option<&'a Path>>>,
    inventory: FxHashMap<&'a Path, &'a Parsed>,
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
    pub(super) fn new(parsed: &'a [ParsedFile<'a>], files: &'a PathSet) -> Self {
        let mut index = Self {
            files,
            parents: fx_map(),
            children: fx_map(),
            inventory: fx_map(),
        };
        for (file, owner, source) in parsed {
            let Some(source) = source else { continue };
            index.inventory.insert(file.as_path(), source);
            for declaration in &source.modules {
                let Some(child) = declared_file(file, owner, declaration, files) else {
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
                return root_source(module.file, owner).then(|| Module::root(module.file));
            };
            let [parent] = parent.as_slice() else {
                return None;
            };
            module = parent.clone();
        }
        None
    }

    pub(super) fn resolve(
        &self,
        mut module: Module<'a>,
        segments: &[String],
    ) -> Option<Module<'a>> {
        for (position, segment) in segments.iter().enumerate() {
            if let Some(target) = self
                .children
                .get(&module)
                .and_then(|children| children.get(segment.as_str()))
            {
                module = Module::root((*target)?);
            } else if self.inventory.get(module.file).is_some_and(|parsed| {
                parsed
                    .inline_modules
                    .iter()
                    .any(|(scope, name)| *scope == module.inline && name == segment)
            }) {
                module.inline.push(segment.clone());
            } else {
                let resolved = position == segments.len() - 1
                    || self.inventory.get(module.file).is_some_and(|parsed| {
                        parsed
                            .types
                            .iter()
                            .any(|(scope, name)| *scope == module.inline && name == segment)
                    });
                return resolved.then_some(module);
            }
        }
        Some(module)
    }
}

fn declared_file<'a>(
    file: &Path,
    owner: &Path,
    declaration: &super::syntax::Module,
    files: &'a PathSet,
) -> Option<&'a Path> {
    let parent = file.parent()?;
    let base = if root_source(file, owner) || file.file_name().is_some_and(|name| name == "mod.rs")
    {
        parent.to_path_buf()
    } else {
        parent.join(file.file_stem()?)
    };
    let base = declaration
        .scope
        .iter()
        .fold(base, |path, part| path.join(part));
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
    module_file(&base.join(&declaration.name), files)
}

fn root_source(file: &Path, owner: &Path) -> bool {
    file == owner.join("src/lib.rs")
        || file == owner.join("src/main.rs")
        || file
            .parent()
            .is_some_and(|directory| directory == owner.join("tests"))
        || (file.file_name().is_some_and(|name| name == "main.rs")
            && file.starts_with(owner.join("tests")))
        || file
            .parent()
            .is_some_and(|directory| directory == owner.join("src/bin"))
        || (file.ends_with("main.rs")
            && file
                .strip_prefix(owner.join("src/bin"))
                .is_ok_and(|path| path.components().count() == 2))
}

fn module_file<'a>(path: &Path, files: &'a PathSet) -> Option<&'a Path> {
    let first = files.get(&path.with_extension("rs"));
    let second = files.get(&path.join("mod.rs"));
    match (first, second) {
        (Some(file), None) | (None, Some(file)) => Some(file.as_path()),
        _ => None,
    }
}
