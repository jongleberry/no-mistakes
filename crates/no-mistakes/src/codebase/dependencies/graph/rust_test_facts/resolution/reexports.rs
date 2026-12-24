//! The files a path consults on its way to what it names. A `use` that the path
//! goes through decides which item is meant, so its file is used too.
use super::{Module, Resolver, ScopedPath};
use crate::codebase::dependencies::graph::{Edge, EdgeKind, NodeId, PathInterner};
use crate::fx::{FxHashMap, PathSet};
use std::path::{Path, PathBuf};

/// A rival name as a path met it: the module, the name, the rest of the path and
/// the alias steps left.
pub(super) type Expansion<'a> = (Module<'a>, String, Vec<String>, usize);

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
            named.extend(target.map(Path::to_path_buf));
            for (used, kind) in uses {
                if kind == EdgeKind::RustUse && Some(used) != target {
                    possible.insert(used.to_path_buf());
                }
                let from = NodeId::file_in(interner, file);
                edges.push((from, NodeId::file_in(interner, used), kind));
            }
        }
        for used in possible.difference(&named) {
            let users = added.entry(used.clone()).or_default();
            users.insert(file.to_path_buf());
        }
    }

    /// The file `path` in `file` ends in, and every other file it uses. It
    /// depends on the file the path ends in. A plan also learns the files with an import or re-export
    /// on the way, which count only when they are what changed.
    fn uses(
        &self,
        path: &ScopedPath,
        file: &'a Path,
    ) -> (Option<&'a Path>, Vec<(&'a Path, EdgeKind)>) {
        self.through.borrow_mut().clear();
        self.targets.borrow_mut().clear();
        self.searched.borrow_mut().clear();
        self.expanded.borrow_mut().clear();
        let target = self.resolve(path, file).map(|target| target.file);
        let mut targets = self.targets.take();
        let mut through = self.through.take();
        if !self.plan_mode {
            targets.clear();
            through.clear();
        }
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

    pub(super) fn pass_through(&self, file: &'a Path) {
        self.through.borrow_mut().push(file);
    }

    /// Conditional imports of one name leave its target open. Each one can be
    /// the target, so each file they lead to is used.
    pub(super) fn pass_rivals(
        &self,
        module: &Module<'a>,
        name: &str,
        suffix: &[String],
        aliases_left: usize,
    ) {
        // Rivals that expand alike are followed once for each path. The rest of
        // the path is part of the key: the same alias can be met again further in.
        let key = (
            module.clone(),
            name.to_string(),
            suffix.to_vec(),
            aliases_left,
        );
        if !self.plan_mode || !self.expanded.borrow_mut().insert(key) {
            return;
        }
        for binding in self.modules.bindings_named(module, name) {
            let target = self.resolve_binding(module.clone(), binding, suffix, aliases_left);
            if let Some(target) = target {
                self.targets.borrow_mut().push(target.file);
            }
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
        let (Some(name), Some((_, parsed))) =
            (segments.first(), self.modules.inventory.get(module.file))
        else {
            return false;
        };
        let key = (module.clone(), name.clone());
        if !self.searched.borrow_mut().insert(key) {
            return false;
        }
        let mut found = false;
        for glob in parsed
            .globs
            .iter()
            .filter(|g| g.path.scope == module.inline)
        {
            let path = &glob.path;
            let source = self.resolve_path(module.clone(), &path.segments, path, left);
            let Some(source) = source.filter(|source| source != module) else {
                continue;
            };
            let supplied = if self.holds(&source, name) {
                let target = self.resolve_in(source, segments, left);
                self.targets.borrow_mut().extend(target.map(|t| t.file));
                true
            } else {
                self.through_globs(&source, segments, left)
            };
            if supplied {
                self.pass_through(module.file);
                found = true;
            }
        }
        found
    }

    pub(super) fn holds(&self, module: &Module<'a>, name: &str) -> bool {
        self.modules.child(module, name).is_some()
            || self.modules.binding(module, name).is_some()
            || self.declares(module, name)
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
