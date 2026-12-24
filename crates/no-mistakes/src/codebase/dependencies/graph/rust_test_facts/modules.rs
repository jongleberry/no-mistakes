use super::syntax::Parsed;
use crate::fx::{fx_map, FxHashMap, PathSet};
use std::path::{Path, PathBuf};
mod bindings;
mod indexing;

pub(super) type ParsedFile<'a> = (&'a PathBuf, &'a Path, Option<Parsed>);
/// Scope, included file, and whether only a test build includes it.
type IncludeEntry<'a> = (Vec<String>, &'a Path, bool);
type ChildEntry<'a> = (Vec<String>, &'a str, &'a Path);

#[derive(Clone, PartialEq, Eq, Hash)]
pub(super) struct Module<'a> {
    pub(super) file: &'a Path,
    pub(super) inline: Vec<String>,
}

struct Attachment<'a> {
    module: Module<'a>,
    test_only: bool,
    include_only: bool,
}

pub(super) struct Modules<'a> {
    pub(super) files: &'a PathSet,
    roots: &'a PathSet,
    parents: FxHashMap<PathBuf, Vec<Attachment<'a>>>,
    children: FxHashMap<Module<'a>, FxHashMap<&'a str, Option<&'a Path>>>,
    children_by_file: FxHashMap<&'a Path, Vec<ChildEntry<'a>>>,
    pub(super) unresolved_includes: PathSet,
    include_links: Vec<(Module<'a>, &'a Path)>,
    includes_by_module: FxHashMap<Module<'a>, Vec<&'a Path>>,
    includes_by_file: FxHashMap<&'a Path, Vec<IncludeEntry<'a>>>,
    pub(super) inventory: FxHashMap<&'a Path, (&'a Path, &'a Parsed)>,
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
        plan_mode: bool,
    ) -> Self {
        let mut index = Self {
            files,
            roots,
            parents: fx_map(),
            children: fx_map(),
            children_by_file: fx_map(),
            unresolved_includes: PathSet::default(),
            include_links: Vec::new(),
            includes_by_module: fx_map(),
            includes_by_file: fx_map(),
            inventory: fx_map(),
        };
        index
            .inventory
            .extend(parsed.iter().filter_map(|(file, owner, source)| {
                Some((file.as_path(), (*owner, source.as_ref()?)))
            }));
        index.register_modules(parsed, plan_mode);
        for parents in index.parents.values_mut() {
            parents.dedup_by(|right, left| {
                if right.module != left.module {
                    return false;
                }
                left.test_only &= right.test_only;
                true
            });
        }
        for (module, map) in &index.children {
            let links = index.children_by_file.entry(module.file).or_default();
            for (&name, target) in map {
                if let Some(child) = target {
                    links.push((module.inline.clone(), name, *child));
                }
            }
        }
        index
    }

    pub(super) fn attachments(&self) -> impl Iterator<Item = (&Path, &Path)> {
        self.parents.iter().flat_map(|(child, parents)| {
            parents
                .iter()
                .filter(|p| !p.include_only)
                .map(|p| (p.module.file, child.as_path()))
        })
    }

    pub(super) fn includes(&self) -> &[(Module<'a>, &'a Path)] {
        &self.include_links
    }

    pub(super) fn test_only_attachments(&self) -> impl Iterator<Item = (&Path, &Path)> {
        self.parents.iter().flat_map(|(child, parents)| {
            parents
                .iter()
                .filter(|p| p.test_only && !p.include_only)
                .map(|p| (p.module.file, child.as_path()))
        })
    }

    pub(super) fn includes_for_file(&self, file: &Path) -> &[IncludeEntry<'a>] {
        self.includes_by_file
            .get(file)
            .map(Vec::as_slice)
            .unwrap_or_default()
    }

    pub(super) fn child_file_links(&self, file: &Path) -> &[(Vec<String>, &'a str, &'a Path)] {
        self.children_by_file
            .get(file)
            .map(Vec::as_slice)
            .unwrap_or_default()
    }

    pub(super) fn parent(&self, mut module: Module<'a>) -> Option<Module<'a>> {
        if module.inline.pop().is_some() {
            return Some(module);
        }
        let [parent] = self.parents.get(module.file)?.as_slice() else {
            return None;
        };
        Some(parent.module.clone())
    }

    pub(super) fn crate_root(&self, file: &'a Path) -> Option<Module<'a>> {
        let mut module = Module::root(file);
        let mut visited = PathSet::default();
        while visited.insert(module.file.to_path_buf()) {
            let Some(parent) = self.parents.get(module.file) else {
                return self
                    .roots
                    .contains(module.file)
                    .then(|| Module::root(module.file));
            };
            let [parent] = parent.as_slice() else {
                return None;
            };
            module = parent.module.clone();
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
        if let Some(targets) = self.includes_by_module.get(module) {
            for &included in targets {
                if let Some(target) = self
                    .children
                    .get(&Module::root(included))
                    .and_then(|children| children.get(name))
                {
                    return Some(target.map(Module::root));
                }
            }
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
}

pub(super) use indexing::declared_file;
include!("test_roots.rs");
