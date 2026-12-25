//! Components handed on in a form whose renders are not followed.

use super::unresolved::Resolve;
use super::{Key, Link};
use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::dependencies::graph::DepGraph;
use crate::codebase::rules::nested_controls::extract::{FileControls, Target};
use crate::fx::FxHashSet;
use std::cell::{OnceCell, RefCell};
use std::path::{Path, PathBuf};

#[derive(Default)]
pub(super) struct Found {
    keys: FxHashSet<Key>,
    pending: Vec<Key>,
    modules: FxHashSet<PathBuf>,
    /// `(module, name)` already followed: many files hand on the same export.
    pub(super) values: FxHashSet<Key>,
}

impl Found {
    pub(super) fn add(&mut self, key: Option<Key>) {
        if let Some(key) = key {
            if self.keys.insert(key.clone()) {
                self.pending.push(key);
            }
        }
    }
}

impl<'a> Link<'a> {
    pub(in super::super) fn new(
        facts: &'a CheckFactMap,
        graph: Option<&'a DepGraph>,
        scope: Option<(&'a Path, Option<&'a AnalysisSession>, FxHashSet<PathBuf>)>,
    ) -> Self {
        let (root, session, selected) = match scope {
            Some((root, session, selected)) => (Some(root), session, Some(selected)),
            None => (None, None, None),
        };
        let workspace = root
            .zip(session)
            .map(|(root, session)| session.workspace(root));
        Self {
            facts,
            graph,
            root,
            session,
            workspace,
            selected,
            escaped: OnceCell::new(),
            tails: OnceCell::new(),
            exported: RefCell::default(),
        }
    }

    /// Gathered once per check, and only if a component could lose its advisory.
    pub(in super::super) fn escaped(&self) -> &FxHashSet<Key> {
        self.escaped.get_or_init(|| {
            let mut found = Found::default();
            let mut unresolved_names = FxHashSet::default();
            for (path, file_facts) in &self.facts.ts {
                if let Some(file) = self.file(path) {
                    self.collect_file_escapes(path, file, &mut found, &mut unresolved_names);
                } else if !self.is_selected(path) {
                    self.collect_unselected_without_facts(
                        path,
                        file_facts,
                        &mut found,
                        &mut unresolved_names,
                    );
                }
            }
            if !unresolved_names.is_empty() {
                for module_path in self.facts.ts.keys() {
                    let Some(facts) = self.file(module_path) else {
                        continue;
                    };
                    for name in &unresolved_names {
                        if facts.exports.contains_key(name) {
                            found.add(self.export(module_path, name, &mut FxHashSet::default()));
                        }
                    }
                }
            }
            // What an escaped component forwards to escapes with it.
            while let Some(key) = found.pending.pop() {
                if let Some(component) = self.component(&key) {
                    for forward in &component.forwards {
                        found.add(self.target(&key.0, forward));
                    }
                }
            }
            found.keys
        })
    }

    pub(super) fn collect_file_escapes(
        &self,
        path: &Path,
        file: &FileControls,
        found: &mut Found,
        unresolved_names: &mut FxHashSet<String>,
    ) {
        for target in &file.values {
            self.value(path, target, found, unresolved_names);
            if let Some(name) = self.unresolved_name(path, target) {
                unresolved_names.insert(name);
            }
        }
        for loaded in &file.loaded {
            self.collect_loaded_escape(path, loaded, found, unresolved_names);
        }
        for used in file.uses.iter().filter(|u| !u.items.is_empty()) {
            if !self.is_selected(path) {
                found.add(self.target(path, &used.target));
            }
            if let Some(name) = self.unresolved_name(path, &used.target) {
                unresolved_names.insert(name);
            }
        }
        for component in file.components.values() {
            for forward in &component.forwards {
                if let Some(name) = self.unresolved_name(path, forward) {
                    unresolved_names.insert(name);
                }
            }
        }
    }

    pub(super) fn value(
        &self,
        path: &Path,
        target: &Target,
        found: &mut Found,
        unresolved_names: &mut FxHashSet<String>,
    ) {
        match target {
            Target::Import(specifier, name) => {
                self.import_value(path, specifier, name, found, unresolved_names);
            }
            Target::Local(local) => {
                let resolved = self.target(path, target);
                if resolved.is_some() {
                    found.add(resolved);
                } else if let Some((specifier, imported)) =
                    self.local_import(path, local, &mut FxHashSet::default())
                {
                    self.import_value(path, specifier, imported, found, unresolved_names);
                }
            }
            Target::Member(..) => found.add(self.target(path, target)),
        }
    }

    /// Every component `file` exports.
    pub(super) fn module(
        &self,
        file: &Path,
        found: &mut Found,
        unresolved_names: &mut FxHashSet<String>,
    ) {
        if !found.modules.insert(file.to_path_buf()) {
            return;
        }
        let Some(facts) = self.file(file) else {
            return;
        };
        for name in facts.exports.keys() {
            let resolved = self.export(file, name, &mut FxHashSet::default());
            if resolved.is_some() {
                found.add(resolved);
            } else if let Some(unresolved) =
                self.barrel_unresolved(file, name, &mut FxHashSet::default())
            {
                unresolved_names.insert(unresolved);
            } else if let Some((decl_file, specifier)) =
                self.unresolved_namespace(file, name, &mut FxHashSet::default())
            {
                self.escape_unresolved_specifier(&decl_file, &specifier, found, unresolved_names);
            }
            if let Some(module) = self.namespace(file, name, &mut FxHashSet::default()) {
                self.module(&module, found, unresolved_names);
            }
        }
        for specifier in &facts.stars {
            match self.resolve_status(file, specifier) {
                Resolve::File(module) => self.module(&module, found, unresolved_names),
                Resolve::Unresolved => {
                    self.escape_unresolved_specifier(file, specifier, found, unresolved_names);
                }
                Resolve::External => {}
            }
        }
    }
}
