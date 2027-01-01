//! Cross-file resolution of hooks, components, and helpers via `DepGraph`.

use super::facts::{Export, FilePendingFacts, Target, UnitFacts};
use no_mistakes_core::codebase::check_facts::CheckFactMap;
use no_mistakes_core::codebase::dependencies::extract::ImportKind;
use no_mistakes_core::codebase::dependencies::graph::{DepGraph, ImportTarget};
use no_mistakes_core::fx::{FxHashMap, FxHashSet};
use std::cell::RefCell;
use std::path::{Path, PathBuf};

pub(super) type Key = (PathBuf, String);

pub(super) enum TargetResolution {
    Resolved(Key),
    Unresolved { name: String },
}

pub(super) struct Link<'a> {
    facts: &'a CheckFactMap,
    graph: Option<&'a DepGraph>,
    root: &'a Path,
    selected: FxHashSet<PathBuf>,
    exported: RefCell<FxHashMap<Key, Option<Key>>>,
}

impl<'a> Link<'a> {
    pub(super) fn new(
        facts: &'a CheckFactMap,
        graph: Option<&'a DepGraph>,
        root: &'a Path,
        selected: FxHashSet<PathBuf>,
    ) -> Self {
        Self {
            facts,
            graph,
            root,
            selected,
            exported: RefCell::new(FxHashMap::default()),
        }
    }

    pub(super) fn facts(&self) -> &'a CheckFactMap {
        self.facts
    }

    pub(super) fn root(&self) -> &'a Path {
        self.root
    }

    pub(super) fn is_selected(&self, path: &Path) -> bool {
        self.selected.contains(path)
    }

    pub(super) fn file(&self, path: &Path) -> Option<&'a FilePendingFacts> {
        let f = self.facts.ts.get(path)?;
        f.shared_pending_id.as_deref()?.downcast_ref()
    }

    pub(super) fn unit(&self, key: &Key) -> Option<&'a UnitFacts> {
        self.file(&key.0)?.units.get(&key.1)
    }

    pub(super) fn resolve_target(&self, file: &Path, target: &Target) -> TargetResolution {
        let mut seen = FxHashSet::default();
        let (name, found) = match target {
            Target::Local(name) => (name, self.local(file, name, &mut seen)),
            Target::Import(spec, name) => (name, self.resolve_export(file, spec, name)),
            Target::Member(spec, ns, name) => {
                let m = self
                    .resolve_module(file, spec)
                    .and_then(|m| self.namespace(&m, ns, &mut seen));
                (name, m.and_then(|m| self.exported(m, name)))
            }
        };
        found.map_or_else(
            || TargetResolution::Unresolved { name: name.clone() },
            TargetResolution::Resolved,
        )
    }

    fn resolve_export(&self, file: &Path, spec: &str, name: &str) -> Option<Key> {
        self.exported(self.resolve_module(file, spec)?, name)
    }

    pub(super) fn resolve_unit(
        &self,
        file: &Path,
        target: &Target,
    ) -> Option<(Key, &'a UnitFacts)> {
        let TargetResolution::Resolved(key) = self.resolve_target(file, target) else {
            return None;
        };
        Some((key.clone(), self.unit(&key)?))
    }

    pub(super) fn is_read_only_helper(&self, file: &Path, target: &Target) -> bool {
        let (mod_path, name) = match target {
            Target::Local(name) => (file.to_path_buf(), name),
            Target::Import(spec, name) => {
                (self.resolve_module(file, spec).unwrap_or_default(), name)
            }
            Target::Member(spec, ns, name) => {
                let m = self
                    .resolve_module(file, spec)
                    .and_then(|m| self.namespace(&m, ns, &mut FxHashSet::default()));
                (m.unwrap_or_default(), name)
            }
        };
        self.file(&mod_path)
            .and_then(|f| f.read_only_fns.get(name))
            .copied()
            .unwrap_or(false)
    }

    fn resolve_module(&self, file: &Path, specifier: &str) -> Option<PathBuf> {
        let graph = self.graph?;
        for kind in [ImportKind::Static, ImportKind::Dynamic, ImportKind::Require] {
            if let Some(ImportTarget::File(path)) =
                graph.runtime_import_target(file, specifier, kind)
            {
                return Some(path.to_owned());
            }
        }
        None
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

    fn local(&self, file: &Path, name: &str, seen: &mut FxHashSet<Key>) -> Option<Key> {
        let facts = self.file(file)?;
        if facts.units.contains_key(name) {
            return Some((file.to_path_buf(), name.to_owned()));
        }
        if let Some((spec, imp)) = facts.imports.get(name) {
            return self.export(&self.resolve_module(file, spec)?, imp, seen);
        }
        let alias = facts.aliases.get(name)?;
        seen.insert((file.to_path_buf(), format!("={name}")))
            .then(|| self.local(file, alias, seen))?
    }

    fn export(&self, file: &Path, name: &str, seen: &mut FxHashSet<Key>) -> Option<Key> {
        if !seen.insert((file.to_path_buf(), name.to_owned())) {
            return None;
        }
        let facts = self.file(file)?;
        match facts.exports.get(name) {
            Some(Export::Local(local)) => self.local(file, local, seen),
            Some(Export::From(spec, imported)) => {
                self.export(&self.resolve_module(file, spec)?, imported, seen)
            }
            Some(Export::Namespace(_)) => None,
            None if name == "default" => None,
            None => {
                let mut found = facts
                    .stars
                    .iter()
                    .filter_map(|spec| self.export(&self.resolve_module(file, spec)?, name, seen));
                let first = found.next()?;
                found.all(|other| other == first).then_some(first)
            }
        }
    }

    fn namespace(&self, file: &Path, name: &str, seen: &mut FxHashSet<Key>) -> Option<PathBuf> {
        if !seen.insert((file.to_path_buf(), format!("*{name}"))) {
            return None;
        }
        let facts = self.file(file)?;
        let (spec, imported) = match facts.exports.get(name) {
            Some(Export::Namespace(spec)) => return self.resolve_module(file, spec),
            Some(Export::From(spec, imported)) => (spec.as_str(), imported.as_str()),
            Some(Export::Local(local)) => {
                let (spec, imported) = facts.imports.get(local)?;
                (spec.as_str(), imported.as_str())
            }
            None => {
                return facts.stars.iter().find_map(|spec| {
                    self.namespace(&self.resolve_module(file, spec)?, name, seen)
                });
            }
        };
        let module = self.resolve_module(file, spec)?;
        if imported == "*" {
            Some(module)
        } else {
            self.namespace(&module, imported, seen)
        }
    }
}
