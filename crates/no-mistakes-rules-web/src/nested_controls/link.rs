//! Follow each JSX use to the component it renders.

mod dynamic_loads;
mod escaped;
mod found;
mod globs;
mod lookup;
mod mocks;
mod render;
mod slot;
mod tail;
mod tail_index;
mod unresolved;

pub(super) use found::EscapeCause;
pub(super) use slot::Slot;

use slot::Placements;

use super::extract::{Component, Export, FileControls, Target};
use no_mistakes_core::codebase::check_facts::CheckFactMap;
use no_mistakes_core::codebase::dependencies::graph::DepGraph;
use no_mistakes_core::codebase::workspace_resolution::IndexedWorkspaceMap;
use no_mistakes_core::fx::{FxHashMap, FxHashSet};
use std::cell::{OnceCell, RefCell};
use std::path::{Path, PathBuf};
use std::sync::Arc;

type Key = (PathBuf, String);

pub(super) struct Link<'a> {
    facts: &'a CheckFactMap,
    /// Without it only components of the same file are followed.
    graph: Option<&'a DepGraph>,
    root: Option<&'a Path>,
    workspace: Option<Arc<IndexedWorkspaceMap>>,
    selected: Option<FxHashSet<PathBuf>>,
    escaped: OnceCell<FxHashMap<Key, EscapeCause>>,
    tails: OnceCell<tail_index::TailIndex>,
    /// What each `(module, export)` means, cached for lookups through `exported`.
    exported: RefCell<FxHashMap<Key, Option<Key>>>,
}

impl<'a> Link<'a> {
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
        if placements.uncertain && !placements.outside {
            if let Some(tag) = self.through_wrapper(key) {
                placements.control = Some(tag);
                placements.uncertain = false;
            }
        }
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
            Target::Local(name) => self.local(file, name, &mut seen, false),
            Target::Import(specifier, name) => self.exported(self.resolve(file, specifier)?, name),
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
}
