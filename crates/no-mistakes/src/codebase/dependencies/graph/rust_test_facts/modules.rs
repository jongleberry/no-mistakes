use super::syntax::Parsed;
use crate::fx::{fx_map, FxHashMap, FxHashSet, PathSet};
use std::path::{Path, PathBuf};
mod bindings;
mod children;
mod files;
mod glob_names;
mod included;
mod indexing;

pub(super) type ParsedFile<'a> = (&'a PathBuf, &'a Path, Option<Parsed>);
/// Scope, included file, and whether only a test build includes it.
type IncludeEntry<'a> = (Vec<String>, &'a Path, bool);
/// Scope, module name, a file it may stand for, and whether only a test build
/// takes that file. One name has several when `cfg` picks between them.
type ChildEntry<'a> = (Vec<String>, &'a str, &'a Path, bool);

#[derive(Clone, PartialEq, Eq, Hash)]
pub(super) struct Module<'a> {
    pub(super) file: &'a Path,
    pub(super) inline: Vec<String>,
}

struct Attachment<'a> {
    module: Module<'a>,
    test_only: bool,
    include_only: bool,
    expr_include: bool,
}

pub(super) struct Modules<'a> {
    pub(super) files: &'a PathSet,
    roots: &'a PathSet,
    parents: FxHashMap<PathBuf, Vec<Attachment<'a>>>,
    children: FxHashMap<Module<'a>, FxHashMap<&'a str, children::ChildFiles<'a>>>,
    children_by_file: FxHashMap<&'a Path, Vec<ChildEntry<'a>>>,
    /// Modules with a name that can have several sources, and those sources.
    sources: FxHashMap<Module<'a>, children::Sources<'a>>,
    /// See [`Self::conditional_beside_globs`].
    pub(super) glob_names: FxHashMap<Module<'a>, FxHashSet<&'a str>>,
    /// Every glob import, once for each module it stands in.
    pub(super) globs: Vec<included::PlacedGlob<'a>>,
    included_imports: included::IncludedImports<'a>,
    included_globs: included::IncludedGlobs<'a>,
    /// Block-local and relocated modules add files outside ordinary name resolution.
    pub(super) extra_module_files: FxHashMap<&'a Path, Vec<&'a Path>>,
    pub(super) unresolved_modules: PathSet,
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
            sources: fx_map(),
            glob_names: fx_map(),
            globs: Vec::new(),
            included_imports: fx_map(),
            included_globs: fx_map(),
            extra_module_files: fx_map(),
            unresolved_modules: PathSet::default(),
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
        if plan_mode {
            index.sources = index.child_sources();
            index.included_imports = index.list_included_imports();
            index.included_globs = index.list_included_globs();
            index.globs = index.list_globs();
            index.glob_names = index.conditional_beside_globs();
        }
        for parents in index.parents.values_mut() {
            parents.dedup_by(|right, left| {
                if right.module != left.module {
                    return false;
                }
                left.test_only &= right.test_only;
                left.include_only &= right.include_only;
                left.expr_include &= right.expr_include;
                true
            });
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

    pub(super) fn child_file_links(&self, file: &Path) -> &[ChildEntry<'a>] {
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

    pub(super) fn only_expr_included_by(&self, file: &Path, owner: &Path) -> bool {
        !self.roots.contains(file)
            && self.parents.get(file).is_some_and(|parents| {
                !parents.is_empty()
                    && parents.iter().all(|attachment| {
                        attachment.include_only
                            && attachment.expr_include
                            && self.owner(attachment.module.file) == Some(owner)
                    })
            })
    }
}

pub(super) use files::{declared_file, declared_files, explicit_mod_path};
include!("test_roots.rs");
