//! Resolve a local binding or a re-export using the prepared module graph.
//! A render proof also requires that no unknown factory or ambiguous star
//! export intervenes. The existing escape analysis still follows these paths.

use super::{Export, Key, Link};
use no_mistakes_core::codebase::dependencies::{extract::ImportKind, graph::ImportTarget};
use no_mistakes_core::fx::FxHashSet;
use std::path::{Path, PathBuf};

impl Link<'_> {
    pub(super) fn scalar_field(&self, path: &Path, local: &str, field: &str) -> Option<bool> {
        let (specifier, name) = self.file(path)?.imports.get(local)?;
        let ImportTarget::File(target) =
            self.graph?
                .import_target_for_kind(path, specifier, ImportKind::Type)?
        else {
            return None;
        };
        let ts = &self.facts.ts.get(target)?.ts;
        if ts.parse_error.is_some() || ts.operational_error.is_some() {
            return None;
        }
        Some(self.file(target)?.label_fields.get(name)?.contains(field))
    }

    fn source(&self, file: &Path, specifier: &str, render: bool) -> Option<PathBuf> {
        if !render {
            return self.resolve(file, specifier);
        }
        // A dynamic import or require can select a different package entry.
        match self
            .graph?
            .runtime_import_target(file, specifier, ImportKind::Static)
        {
            Some(ImportTarget::File(path)) => Some(path.to_owned()),
            _ => None,
        }
    }

    /// Resolve a top-level binding to a component or, for render proofs, a formatter.
    pub(super) fn local(
        &self,
        file: &Path,
        name: &str,
        seen: &mut FxHashSet<Key>,
        render: bool,
    ) -> Option<Key> {
        let facts = self.file(file)?;
        if render && (facts.opaque.contains(name) || seen.len() > 48) {
            return None;
        }
        if facts.components.contains_key(name) || (render && facts.formatters.contains(name)) {
            return Some((file.to_path_buf(), name.to_owned()));
        }
        if let Some((specifier, imported)) = facts.imports.get(name) {
            return self.lookup(
                &self.source(file, specifier, render)?,
                imported,
                seen,
                render,
            );
        }
        let alias = facts.aliases.get(name)?;
        seen.insert((file.to_path_buf(), format!("={name}")))
            .then(|| self.local(file, alias, seen, render))
            .flatten()
    }

    /// The component a module exports as `name`, through barrel files.
    pub(super) fn export(&self, file: &Path, name: &str, seen: &mut FxHashSet<Key>) -> Option<Key> {
        self.lookup(file, name, seen, false)
    }

    fn lookup(
        &self,
        file: &Path,
        name: &str,
        seen: &mut FxHashSet<Key>,
        render: bool,
    ) -> Option<Key> {
        if !seen.insert((file.to_path_buf(), name.to_owned())) {
            return None;
        }
        let facts = self.file(file)?;
        if render && (facts.opaque.contains(name) || seen.len() > 48) {
            return None;
        }
        match facts.exports.get(name) {
            Some(Export::Local(local)) => self.local(file, local, seen, render),
            Some(Export::From(specifier, imported)) => self.lookup(
                &self.source(file, specifier, render)?,
                imported,
                seen,
                render,
            ),
            Some(Export::Namespace(_)) => None,
            None if name == "default" || (render && facts.stars.len() != 1) => None,
            None => {
                let mut found = facts.stars.iter().filter_map(|specifier| {
                    self.lookup(&self.source(file, specifier, render)?, name, seen, render)
                });
                let first = found.next()?;
                found.all(|other| other == first).then_some(first)
            }
        }
    }

    /// The module behind the namespace `file` exports as `name`.
    pub(super) fn namespace(
        &self,
        file: &Path,
        name: &str,
        seen: &mut FxHashSet<Key>,
    ) -> Option<PathBuf> {
        if !seen.insert((file.to_path_buf(), format!("*{name}"))) {
            return None;
        }
        let facts = self.file(file)?;
        let (specifier, imported) = match facts.exports.get(name) {
            Some(Export::Namespace(specifier)) => return self.resolve(file, specifier),
            Some(Export::From(specifier, imported)) => (specifier.as_str(), imported.as_str()),
            Some(Export::Local(local)) => self.local_import(file, local, seen)?,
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
}
