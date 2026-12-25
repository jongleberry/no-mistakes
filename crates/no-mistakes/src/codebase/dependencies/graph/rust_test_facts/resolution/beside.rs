//! What another build can take for a name, followed beside what the name is here.
//! Following it must not change where the path itself looks.
use super::{Module, Resolver};
use crate::fx::{FxHashMap, FxHashSet};
use std::cell::RefCell;
use std::hash::Hash;
use std::path::Path;

/// A name can have rivals of each kind. Following one must not skip another.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(in super::super) enum Kind {
    Import,
    Module,
    Glob,
}

/// A rival name as a path met it. The rest of the path is a part of it: the
/// same name can be met again further in.
#[derive(Clone, PartialEq, Eq, Hash)]
pub(in super::super) struct Expansion<'a> {
    kind: Kind,
    module: Module<'a>,
    name: String,
    suffix: Vec<String>,
    aliases_left: usize,
}

/// The targets, and the files with an import on the way, of each rival name.
type Expansions<'a> = FxHashMap<Expansion<'a>, (Vec<Module<'a>>, Vec<&'a Path>)>;

/// The rivals followed for the current path.
#[derive(Default)]
pub(in super::super) struct Rivals<'a> {
    expanded: RefCell<Expansions<'a>>,
    /// `expanded` for what is followed beside a module. It skips the imports in
    /// `following`, so the path itself must not take its results.
    aside: RefCell<Expansions<'a>>,
    /// The names of modules whose imports are being followed.
    following: RefCell<Vec<(Module<'a>, String)>>,
}

impl Rivals<'_> {
    pub(super) fn clear(&self) {
        self.expanded.borrow_mut().clear();
        self.aside.borrow_mut().clear();
    }
}

impl<'a> Expansion<'a> {
    pub(super) fn new(
        kind: Kind,
        module: &Module<'a>,
        name: &str,
        suffix: &[String],
        aliases_left: usize,
    ) -> Self {
        Self {
            kind,
            module: module.clone(),
            name: name.to_string(),
            suffix: suffix.to_vec(),
            aliases_left,
        }
    }
}

impl<'a> Resolver<'a, '_> {
    /// Rivals that expand alike are followed once for each path. A second route
    /// to them gets what the first one found. `search` can clear `searched`: the
    /// files that one rival looks in still count for the others and for the path.
    pub(super) fn expand(&self, key: Expansion<'a>, search: impl FnOnce()) {
        if let Some((targets, through)) = self.rivals.expanded.borrow().get(&key) {
            self.targets.borrow_mut().extend_from_slice(targets);
            self.through.borrow_mut().extend_from_slice(through);
            return;
        }
        self.rivals
            .expanded
            .borrow_mut()
            .insert(key.clone(), Default::default());
        let searched = self.searched.take();
        let (targets, through) = (self.targets.borrow().len(), self.through.borrow().len());
        search();
        self.searched.replace(searched);
        let found = (
            unique_from(&self.targets, targets),
            unique_from(&self.through, through),
        );
        self.rivals.expanded.borrow_mut().insert(key, found);
    }

    /// Another build can have an import for the module that `segments` starts
    /// with, or take the name from a glob import. The module still decides the
    /// path, and what the imports lead to is used too. An import that goes
    /// through that module means the module, so it does not start over. One that
    /// leads nowhere on this path, such as a function, uses no file.
    pub(super) fn pass_beside(
        &self,
        module: &Module<'a>,
        segments: &[String],
        aliases_left: usize,
        globs: bool,
    ) {
        let Some((name, suffix)) = segments.split_first().filter(|_| self.plan_mode) else {
            return;
        };
        let supplied = globs.then(|| self.supplied(module, name)).flatten();
        let imported = self.modules.binding(module, name).is_some()
            || !self.modules.included_imports(module, name).is_empty();
        if !imported && supplied.is_none() {
            return;
        }
        let entry = (module.clone(), name.to_string());
        if self.rivals.following.borrow().contains(&entry) {
            return;
        }
        let outermost = self.rivals.following.borrow().is_empty();
        if outermost {
            self.rivals.expanded.swap(&self.rivals.aside);
        }
        self.rivals.following.borrow_mut().push(entry);
        let (targets, through) = (self.targets.borrow().len(), self.through.borrow().len());
        self.pass_rivals(module, name, suffix, aliases_left);
        if let Some(supplied) = supplied {
            self.pass_supplied(&supplied, module, (name, segments), aliases_left);
        }
        if self.targets.borrow().len() > targets {
            self.pass_through(module.file);
        } else {
            self.through.borrow_mut().truncate(through);
        }
        self.rivals.following.borrow_mut().pop();
        if outermost {
            self.rivals.expanded.swap(&self.rivals.aside);
        }
    }
}

/// Drops the repeats in the part of `list` from `start` on, and returns that part.
fn unique_from<T: Clone + Eq + Hash>(list: &RefCell<Vec<T>>, start: usize) -> Vec<T> {
    let mut seen = FxHashSet::default();
    let mut list = list.borrow_mut();
    let mut found = list.split_off(start);
    found.retain(|item| seen.insert(item.clone()));
    list.extend_from_slice(&found);
    found
}
