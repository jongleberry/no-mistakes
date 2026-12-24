//! Components handed on in a form whose renders are not followed.

use super::{Key, Link};
use crate::codebase::rules::nested_controls::extract::Target;
use crate::fx::FxHashSet;
use std::path::{Path, PathBuf};

#[derive(Default)]
struct Found {
    keys: FxHashSet<Key>,
    pending: Vec<Key>,
    modules: FxHashSet<PathBuf>,
    /// `(module, name)` already followed: many files hand on the same export.
    values: FxHashSet<Key>,
}

impl Found {
    fn add(&mut self, key: Option<Key>) {
        if let Some(key) = key {
            if self.keys.insert(key.clone()) {
                self.pending.push(key);
            }
        }
    }
}

impl Link<'_> {
    /// Gathered once per check, and only if a component could lose its advisory.
    pub(in super::super) fn escaped(&self) -> &FxHashSet<Key> {
        self.escaped.get_or_init(|| {
            let mut found = Found::default();
            for path in self.facts.ts.keys() {
                let Some(file) = self.file(path) else {
                    continue;
                };
                for target in &file.values {
                    self.value(path, target, &mut found);
                }
                for specifier in &file.loaded {
                    if let Some(module) = self.resolve(path, specifier) {
                        self.module(&module, &mut found);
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

    fn value(&self, path: &Path, target: &Target, found: &mut Found) {
        let Target::Import(specifier, name) = target else {
            found.add(self.target(path, target));
            return;
        };
        let Some(module) = self.resolve(path, specifier) else {
            return;
        };
        if !found.values.insert((module.clone(), name.clone())) {
            return;
        }
        found.add(self.target(path, target));
        // The value may be a whole namespace.
        if name == "*" {
            self.module(&module, found);
        } else if let Some(module) = self.namespace(&module, name, &mut FxHashSet::default()) {
            self.module(&module, found);
        }
    }

    /// Every component `file` exports.
    fn module(&self, file: &Path, found: &mut Found) {
        if !found.modules.insert(file.to_path_buf()) {
            return;
        }
        let Some(facts) = self.file(file) else {
            return;
        };
        for name in facts.exports.keys() {
            found.add(self.export(file, name, &mut FxHashSet::default()));
            if let Some(module) = self.namespace(file, name, &mut FxHashSet::default()) {
                self.module(&module, found);
            }
        }
        for specifier in &facts.stars {
            if let Some(module) = self.resolve(file, specifier) {
                self.module(&module, found);
            }
        }
    }
}
