//! Follow each JSX use to the component it renders.

use super::extract::{Component, Export, FileControls, Target};
use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::dependencies::extract::ImportKind;
use crate::codebase::dependencies::graph::{DepGraph, ImportTarget};
use crate::fx::FxHashSet;
use std::path::{Path, PathBuf};

/// What a component is proven to put around its `children`.
pub(super) enum Slot {
    /// No native control is known to surround them.
    Open,
    Inside(&'static str),
    /// Some of its render paths put them in a control, or might.
    Possible,
}

#[derive(Default)]
struct Placements {
    control: Option<&'static str>,
    uncertain: bool,
    outside: bool,
}

impl Placements {
    fn add(&mut self, other: Self) {
        self.control = self.control.or(other.control);
        self.uncertain |= other.uncertain;
        self.outside |= other.outside;
    }

    fn slot(&self) -> Slot {
        match self.control {
            None if !self.uncertain => Slot::Open,
            Some(tag) if !self.uncertain && !self.outside => Slot::Inside(tag),
            _ => Slot::Possible,
        }
    }
}

type Key = (PathBuf, String);

pub(super) struct Link<'a> {
    pub(super) facts: &'a CheckFactMap,
    /// Without it only components of the same file are followed.
    pub(super) graph: Option<&'a DepGraph>,
}

impl<'a> Link<'a> {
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
                self.export(&self.resolve(file, specifier)?, name, &mut seen)
            }
        }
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

    fn resolve(&self, file: &Path, specifier: &str) -> Option<PathBuf> {
        let graph = self.graph?;
        match graph.import_target_for_kind(file, specifier, ImportKind::Static) {
            Some(ImportTarget::File(path)) => Some(path.clone()),
            _ => None,
        }
    }
}
