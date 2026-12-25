//! Indirect alias and namespace routes for unresolved imports and escapes.

use super::escaped::Found;
use super::unresolved::Resolve;
use super::{Key, Link};
use crate::codebase::rules::nested_controls::extract::Export;
use crate::fx::FxHashSet;
use std::path::{Path, PathBuf};

impl Link<'_> {

    /// Follow an imported value or whole namespace, escaping unresolved `*` loads.
    pub(super) fn import_value(
        &self,
        path: &Path,
        specifier: &str,
        name: &str,
        found: &mut Found,
        unresolved_names: &mut FxHashSet<String>,
    ) {
        match self.resolve_status(path, specifier) {
            Resolve::File(module) => {
                if !found.values.insert((module.clone(), name.to_owned())) {
                    return;
                }
                found.add(self.exported(module.clone(), name));
                if name == "*" {
                    self.module(&module, found, unresolved_names);
                } else if let Some(ns_mod) =
                    self.namespace(&module, name, &mut FxHashSet::default())
                {
                    self.module(&ns_mod, found, unresolved_names);
                } else if let Some((decl_file, spec)) =
                    self.unresolved_namespace(&module, name, &mut FxHashSet::default())
                {
                    self.escape_unresolved_specifier(&decl_file, &spec, found, unresolved_names);
                }
            }
            Resolve::Unresolved if name == "*" => {
                if found
                    .values
                    .insert((path.to_path_buf(), format!("*{specifier}")))
                {
                    self.escape_unresolved_specifier(path, specifier, found, unresolved_names);
                }
            }
            Resolve::Unresolved | Resolve::External => {}
        }
    }

    /// Find an unresolved `export * as` or `import * as` behind a named namespace export.
    pub(super) fn unresolved_namespace(
        &self,
        file: &Path,
        name: &str,
        seen: &mut FxHashSet<Key>,
    ) -> Option<(PathBuf, String)> {
        if !seen.insert((file.to_path_buf(), format!("?*{name}"))) {
            return None;
        }
        let facts = self.file(file)?;
        match facts.exports.get(name) {
            Some(Export::Namespace(specifier)) => {
                matches!(self.resolve_status(file, specifier), Resolve::Unresolved)
                    .then(|| (file.to_path_buf(), specifier.clone()))
            }
            Some(Export::From(specifier, imported)) => {
                self.follow_unresolved_namespace(file, specifier, imported, seen)
            }
            Some(Export::Local(local)) => {
                let (specifier, imported) = self.local_import(file, local, seen)?;
                self.follow_unresolved_namespace(file, specifier, imported, seen)
            }
            None => facts
                .stars
                .iter()
                .find_map(|specifier| self.follow_unresolved_namespace(file, specifier, name, seen)),
        }
    }

    fn follow_unresolved_namespace(
        &self,
        file: &Path,
        specifier: &str,
        imported: &str,
        seen: &mut FxHashSet<Key>,
    ) -> Option<(PathBuf, String)> {
        match self.resolve_status(file, specifier) {
            Resolve::Unresolved => {
                (imported == "*").then(|| (file.to_path_buf(), specifier.to_owned()))
            }
            Resolve::File(module) if imported != "*" => {
                self.unresolved_namespace(&module, imported, seen)
            }
            Resolve::File(_) | Resolve::External => None,
        }
    }

    pub(super) fn local_import<'b>(
        &'b self,
        file: &Path,
        name: &str,
        seen: &mut FxHashSet<Key>,
    ) -> Option<(&'b str, &'b str)> {
        if !seen.insert((file.to_path_buf(), format!("~{name}"))) {
            return None;
        }
        let facts = self.file(file)?;
        if let Some((specifier, imported)) = facts.imports.get(name) {
            return Some((specifier.as_str(), imported.as_str()));
        }
        let alias = facts.aliases.get(name)?;
        self.local_import(file, alias, seen)
    }

    pub(super) fn local_unresolved(
        &self,
        file: &Path,
        name: &str,
        seen: &mut FxHashSet<Key>,
    ) -> Option<String> {
        let (specifier, imported) = self.local_import(file, name, seen)?;
        self.follow_unresolved(file, specifier, imported, seen)
    }

    fn resolve_member_step(
        &self,
        file: &Path,
        specifier: &str,
        imported: Option<&str>,
        member: &str,
        seen: &mut FxHashSet<Key>,
    ) -> Option<String> {
        match self.resolve_status(file, specifier) {
            Resolve::Unresolved => (member != "*").then(|| member.to_owned()),
            Resolve::File(module) => match imported {
                Some("*") | None => self.barrel_unresolved(&module, member, seen),
                Some(name) => self.namespace_unresolved(&module, name, member, seen),
            },
            Resolve::External => None,
        }
    }

    pub(super) fn namespace_unresolved(
        &self,
        file: &Path,
        namespace: &str,
        member: &str,
        seen: &mut FxHashSet<Key>,
    ) -> Option<String> {
        if !seen.insert((file.to_path_buf(), format!("*{namespace}"))) {
            return None;
        }
        let facts = self.file(file)?;
        match facts.exports.get(namespace) {
            Some(Export::Namespace(specifier)) => {
                self.resolve_member_step(file, specifier, None, member, seen)
            }
            Some(Export::From(specifier, imported)) => {
                self.resolve_member_step(file, specifier, Some(imported), member, seen)
            }
            Some(Export::Local(local)) => {
                let (specifier, imported) = self.local_import(file, local, seen)?;
                self.resolve_member_step(file, specifier, Some(imported), member, seen)
            }
            None => facts.stars.iter().find_map(|specifier| {
                self.resolve_member_step(file, specifier, Some(namespace), member, seen)
            }),
        }
    }
}
