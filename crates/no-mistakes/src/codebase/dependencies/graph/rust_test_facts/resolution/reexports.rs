//! The files a path consults on its way to what it names. A `use` that the path
//! goes through decides which item is meant, so its file is used too.
use super::{Module, Resolver, ScopedPath};
use crate::codebase::dependencies::graph::{Edge, EdgeKind, NodeId, PathInterner};
use crate::fx::{FxHashMap, PathSet};
use std::path::{Path, PathBuf};

impl<'a> Resolver<'a, '_> {
    /// Adds the edges of every path in `file`, and records in `added` the
    /// files it uses only because a glob or conditional import may supply them.
    pub(in super::super) fn link<'p>(
        &self,
        paths: impl Iterator<Item = &'p ScopedPath>,
        file: &'a Path,
        interner: &PathInterner,
        added: &mut FxHashMap<PathBuf, PathSet>,
        edges: &mut Vec<Edge>,
    ) {
        let (mut named, mut possible) = (PathSet::default(), PathSet::default());
        for path in paths {
            let (target, uses) = self.uses(path, file);
            if let Some(target_file) = target {
                named.insert(target_file.to_path_buf());
                named.extend(
                    self.modules
                        .link_aliases(target_file)
                        .iter()
                        .map(|alias| alias.to_path_buf()),
                );
            }
            for (used, kind) in uses {
                if kind == EdgeKind::RustUse && Some(used) != target {
                    possible.insert(used.to_path_buf());
                }
                let from = NodeId::file_in(interner, file);
                edges.push((from.clone(), NodeId::file_in(interner, used), kind));
                for &alias in self.modules.link_aliases(used) {
                    if kind == EdgeKind::RustUse && Some(used) != target {
                        possible.insert(alias.to_path_buf());
                    }
                    edges.push((from.clone(), NodeId::file_in(interner, alias), kind));
                }
            }
        }
        for used in possible.difference(&named) {
            let users = added.entry(used.clone()).or_default();
            users.insert(file.to_path_buf());
        }
    }

    /// Where `segments` ends when its first, `name`, is no module of `module`: an
    /// import, a type, or what a glob brings in.
    pub(super) fn resolve_name(
        &self,
        module: Module<'a>,
        name: &str,
        segments: &[String],
        aliases_left: usize,
    ) -> Option<Module<'a>> {
        let suffix = &segments[1..];
        if self.includes(&module, name) {
            self.pass_beside(&module, segments, aliases_left, true);
        }
        if let Some(binding) = self.modules.binding(&module, name) {
            // Conditional imports leave the name open, and still decide it.
            self.pass_through(module.file);
            let Some(binding) = binding else {
                self.pass_rivals(&module, name, suffix, aliases_left);
                return None;
            };
            return self.resolve_binding(module, binding, suffix, aliases_left);
        }
        if !self.holds(&module, name) {
            self.through_globs(&module, segments, aliases_left);
        }
        let resolved = suffix.is_empty() || self.modules.declares_type(&module, name);
        resolved.then_some(module)
    }

    /// The file `path` in `file` ends in, and every other file it uses. A plan
    /// also learns the files with an import or re-export on the way, which count
    /// only when they are what changed.
    fn uses(
        &self,
        path: &ScopedPath,
        file: &'a Path,
    ) -> (Option<&'a Path>, Vec<(&'a Path, EdgeKind)>) {
        self.clear();
        let target = self.resolve(path, file).map(|target| target.file);
        let rivals = self.targets.take().into_iter();
        let mut targets: Vec<_> = rivals.map(|rival| rival.file).collect();
        let mut through = self.through.take();
        targets.extend(target);
        targets.sort_unstable();
        targets.dedup();
        through.sort_unstable();
        through.dedup();
        through.retain(|used| !targets.contains(used));
        let targets = targets.into_iter().map(|used| (used, EdgeKind::RustUse));
        let through = through
            .into_iter()
            .map(|used| (used, EdgeKind::RustReexport));
        let uses = targets
            .chain(through)
            .filter(|(used, _)| *used != file)
            .collect();
        (target, uses)
    }

    /// Forgets the path before. What the globs bring in stays.
    pub(super) fn clear(&self) {
        self.through.borrow_mut().clear();
        self.targets.borrow_mut().clear();
        self.searched.borrow_mut().clear();
        self.rivals.clear();
    }

    pub(super) fn pass_through(&self, file: &'a Path) {
        if self.plan_mode {
            self.through.borrow_mut().push(file);
        }
    }

    /// Records what the glob imports of `module` bring in under the first of
    /// `segments`, and reports whether any does. The path still ends where it
    /// did without them.
    pub(super) fn through_globs(
        &self,
        module: &Module<'a>,
        segments: &[String],
        aliases_left: usize,
    ) -> bool {
        let Some(left) = aliases_left.checked_sub(1).filter(|_| self.plan_mode) else {
            return false;
        };
        let Some(name) = segments.first() else {
            return false;
        };
        let key = (module.clone(), name.clone());
        if !self.searched.borrow_mut().insert(key) {
            return false;
        }
        let mut found = false;
        for (file, path) in self.modules.globs_of(module) {
            // The glob's own rivals are where it may look, not what is used.
            let known = self.targets.borrow().len();
            let source = self.resolve_path(module.clone(), &path.segments, path, left);
            let mut sources = self.targets.borrow_mut().split_off(known);
            sources.extend(source);
            for source in sources.into_iter().filter(|source| source != module) {
                let supplied = if self.holds(&source, name) || self.includes(&source, name) {
                    let target = self.resolve_in(source, segments, left);
                    self.targets.borrow_mut().extend(target);
                    true
                } else {
                    self.through_globs(&source, segments, left)
                };
                if supplied {
                    self.pass_through(module.file);
                    self.pass_through(file);
                    found = true;
                }
            }
        }
        found
    }

    pub(super) fn holds(&self, module: &Module<'a>, name: &str) -> bool {
        self.modules.child(module, name).is_some()
            || self.modules.binding(module, name).is_some()
            || self.declares(module, name)
    }

    /// Whether a file that `module` includes imports `name`. That import can be
    /// for another build, so it only adds to where a path looks.
    pub(super) fn includes(&self, module: &Module<'a>, name: &str) -> bool {
        !self.modules.included_imports(module, name).is_empty()
    }

    fn declares(&self, module: &Module<'a>, name: &str) -> bool {
        self.modules
            .inventory
            .get(module.file)
            .is_some_and(|(_, parsed)| {
                parsed.decls.iter().any(|decl| {
                    decl.scope == module.inline && decl.name == name && !decl.kind.is_macro()
                })
            })
    }
}
