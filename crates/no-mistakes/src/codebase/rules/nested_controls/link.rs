//! Follow each JSX use to the component it renders.

mod escaped;
mod slot;

pub(super) use slot::Slot;

use slot::Placements;

use super::extract::{Component, Export, FileControls, Target};
use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::dependencies::extract::ImportKind;
use crate::codebase::dependencies::graph::{DepGraph, ImportTarget};
use crate::fx::{FxHashMap, FxHashSet};
use std::cell::{OnceCell, RefCell};
use std::path::{Path, PathBuf};

type Key = (PathBuf, String);

pub(super) struct Link<'a> {
    facts: &'a CheckFactMap,
    /// Without it only components of the same file are followed.
    graph: Option<&'a DepGraph>,
    escaped: OnceCell<FxHashSet<Key>>,
    /// What each `(module, export)` means: barrel files are walked once.
    exported: RefCell<FxHashMap<Key, Option<Key>>>,
}

impl<'a> Link<'a> {
    pub(super) fn new(facts: &'a CheckFactMap, graph: Option<&'a DepGraph>) -> Self {
        Self {
            facts,
            graph,
            escaped: OnceCell::new(),
            exported: RefCell::default(),
        }
    }

    pub(super) fn facts(&self) -> &'a CheckFactMap {
        self.facts
    }

    pub(super) fn has_graph(&self) -> bool {
        self.graph.is_some()
    }

    pub(super) fn file(&self, path: &Path) -> Option<&'a FileControls> {
        let facts = self.facts.ts.get(path)?;
        facts.nested_controls.as_deref()?.downcast_ref()
    }

    pub(super) fn slot(&self, file: &Path, target: &Target) -> Slot {
        match self.target(file, target) {
            Some(key) => self.placements(&key, &mut FxHashSet::default()).slot(),
            None => Slot::Open,
        }
    }

    fn placements(&self, key: &Key, visiting: &mut FxHashSet<Key>) -> Placements {
        let mut placements = Placements::default();
        let Some(component) = self.component(key) else {
            return placements;
        };
        if !visiting.insert(key.clone()) {
            return placements;
        }
        placements.control = component.control;
        placements.uncertain = component.uncertain;
        placements.outside = component.outside;
        for forward in &component.forwards {
            let next = self.target(&key.0, forward);
            if next.as_ref().is_some_and(|next| visiting.contains(next)) {
                continue;
            }
            let found = next.map(|next| self.placements(&next, visiting));
            match found {
                Some(found) if found.control.is_some() || found.uncertain || found.outside => {
                    placements.add(found);
                }
                _ => placements.outside = true,
            }
        }
        visiting.remove(key);
        placements
    }

    fn component(&self, key: &Key) -> Option<&'a Component> {
        self.file(&key.0)?.components.get(&key.1)
    }

    fn target(&self, file: &Path, target: &Target) -> Option<Key> {
        let mut seen = FxHashSet::default();
        match target {
            Target::Local(name) => self.local(file, name, &mut seen),
            Target::Import(specifier, name) => {
                self.exported(self.resolve(file, specifier)?, name)
            }
            Target::Member(specifier, namespace, name) => {
                let module = self.resolve(file, specifier)?;
                let module = self.namespace(&module, namespace, &mut seen)?;
                self.exported(module, name)
            }
        }
    }

    fn exported(&self, module: PathBuf, name: &str) -> Option<Key> {
        let key = (module, name.to_owned());
        if let Some(found) = self.exported.borrow().get(&key) {
            return found.clone();
        }
        let found = self.export(&key.0, name, &mut FxHashSet::default());
        self.exported.borrow_mut().insert(key, found.clone());
        found
    }

    /// The component behind a top-level binding of `file`.
    fn local(&self, file: &Path, name: &str, seen: &mut FxHashSet<Key>) -> Option<Key> {
        let facts = self.file(file)?;
        if facts.components.contains_key(name) {
            return Some((file.to_path_buf(), name.to_owned()));
        }
        if let Some((specifier, imported)) = facts.imports.get(name) {
            return self.export(&self.resolve(file, specifier)?, imported, seen);
        }
        let alias = facts.aliases.get(name)?;
        seen.insert((file.to_path_buf(), format!("={name}")))
            .then(|| self.local(file, alias, seen))
            .flatten()
    }

    /// The component a module exports as `name`, through barrel files.
    fn export(&self, file: &Path, name: &str, seen: &mut FxHashSet<Key>) -> Option<Key> {
        if !seen.insert((file.to_path_buf(), name.to_owned())) {
            return None;
        }
        let facts = self.file(file)?;
        match facts.exports.get(name) {
            Some(Export::Local(local)) => self.local(file, local, seen),
            Some(Export::From(specifier, imported)) => {
                self.export(&self.resolve(file, specifier)?, imported, seen)
            }
            Some(Export::Namespace(_)) => None,
            None if name == "default" => None,
            None => {
                let mut found = facts.stars.iter().filter_map(|specifier| {
                    self.export(&self.resolve(file, specifier)?, name, seen)
                });
                let first = found.next()?;
                found.all(|other| other == first).then_some(first)
            }
        }
    }

    /// The module behind the namespace `file` exports as `name`.
    fn namespace(&self, file: &Path, name: &str, seen: &mut FxHashSet<Key>) -> Option<PathBuf> {
        if !seen.insert((file.to_path_buf(), format!("*{name}"))) {
            return None;
        }
        let facts = self.file(file)?;
        let (specifier, imported) = match facts.exports.get(name) {
            Some(Export::Namespace(specifier)) => return self.resolve(file, specifier),
            Some(Export::From(specifier, imported)) => (specifier, imported),
            Some(Export::Local(local)) => {
                let (specifier, imported) = facts.imports.get(local)?;
                (specifier, imported)
            }
            None => {
                return facts.stars.iter().find_map(|specifier| {
                    self.namespace(&self.resolve(file, specifier)?, name, seen)
                });
            }
        };
        let module = self.resolve(file, specifier)?;
        if imported == "*" {
            Some(module)
        } else {
            self.namespace(&module, imported, seen)
        }
    }

    fn resolve(&self, file: &Path, specifier: &str) -> Option<PathBuf> {
        let graph = self.graph?;
        [ImportKind::Static, ImportKind::Dynamic, ImportKind::Require]
            .into_iter()
            .find_map(
                |kind| match graph.import_target_for_kind(file, specifier, kind) {
                    Some(ImportTarget::File(path)) => Some(path.clone()),
                    _ => None,
                },
            )
    }
}
