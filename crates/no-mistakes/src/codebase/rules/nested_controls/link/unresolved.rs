//! Unresolved imports and unselected files that may hide component uses.

use super::escaped::Found;
use super::{Key, Link};
use crate::codebase::check_facts::CheckFileFacts;
use crate::codebase::dependencies::extract::{ImportKind, ImportedBindingKind};
use crate::codebase::dependencies::graph::ImportTarget;
use crate::codebase::rules::nested_controls::extract::{Export, Target};
use crate::codebase::ts_source::facts::TsFileFacts;
use crate::fx::FxHashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub(super) enum Resolve {
    File(PathBuf),
    Unresolved,
    External,
}

impl Resolve {
    pub(super) fn file(self) -> Option<PathBuf> {
        match self {
            Self::File(path) => Some(path),
            Self::Unresolved | Self::External => None,
        }
    }
}

impl Link<'_> {
    pub(super) fn is_selected(&self, path: &Path) -> bool {
        self.selected
            .as_ref()
            .is_none_or(|selected| selected.contains(path))
    }

    pub(super) fn resolve(&self, file: &Path, specifier: &str) -> Option<PathBuf> {
        self.resolve_status(file, specifier).file()
    }

    pub(super) fn resolve_status(&self, file: &Path, specifier: &str) -> Resolve {
        let Some(graph) = self.graph else {
            return Resolve::External;
        };
        let mut unresolved = false;
        let mut seen = false;
        for kind in [ImportKind::Static, ImportKind::Dynamic, ImportKind::Require] {
            match graph.import_target_for_kind(file, specifier, kind) {
                Some(ImportTarget::File(path)) => return Resolve::File(path.clone()),
                Some(ImportTarget::Unresolved | ImportTarget::Ambiguous) => {
                    seen = true;
                    unresolved = true;
                }
                Some(ImportTarget::External) => seen = true,
                None => {}
            }
        }
        if unresolved || (!seen && self.file(file).is_none()) {
            Resolve::Unresolved
        } else {
            Resolve::External
        }
    }

    pub(in super::super) fn export_resolves_to(
        &self,
        file: &Path,
        export_name: &str,
        component_name: &str,
    ) -> bool {
        self.export(file, export_name, &mut FxHashSet::default())
            .is_some_and(|(path, name)| path == file && name == component_name)
    }

    pub(super) fn collect_unselected_without_facts(
        &self,
        path: &Path,
        file_facts: &CheckFileFacts,
        found: &mut Found,
        unresolved_names: &mut FxHashSet<String>,
    ) {
        let failure = crate::codebase::analysis_session::parsing::unread::failure(
            file_facts.parse_error.as_deref(),
            file_facts.ts.operational_error.as_deref(),
        );
        if let (Some(failure), Some(root), Some(session)) = (failure, self.root, self.session) {
            let reread = session.reread_program(root, path, &failure, |program, source| {
                Arc::new(super::super::extract::collect(source, program, None))
            });
            if let Ok(reread) = reread {
                self.collect_file_escapes(path, &reread, found, unresolved_names);
                return;
            }
        }
        if file_facts.parse_error.is_some() {
            self.collect_unparsed_imports(path, &file_facts.ts, found, unresolved_names);
        }
    }

    fn collect_unparsed_imports(
        &self,
        path: &Path,
        ts: &TsFileFacts,
        found: &mut Found,
        unresolved_names: &mut FxHashSet<String>,
    ) {
        for binding in ts.imported_bindings.iter().filter(|b| !b.is_type_only) {
            match self.resolve_status(path, &binding.specifier) {
                Resolve::File(module) => match binding.kind {
                    ImportedBindingKind::Namespace => self.module(&module, found),
                    ImportedBindingKind::Default => {
                        found.add(self.export(&module, "default", &mut FxHashSet::default()));
                    }
                    ImportedBindingKind::Named => {
                        found.add(self.export(
                            &module,
                            &binding.imported,
                            &mut FxHashSet::default(),
                        ));
                    }
                },
                Resolve::Unresolved => match binding.kind {
                    ImportedBindingKind::Default => {
                        unresolved_names.insert("default".into());
                    }
                    ImportedBindingKind::Named => {
                        unresolved_names.insert(binding.imported.clone());
                    }
                    ImportedBindingKind::Namespace => {}
                },
                Resolve::External => {}
            }
        }
    }

    pub(super) fn unresolved_name(&self, path: &Path, target: &Target) -> Option<String> {
        let (specifier, name) = match target {
            Target::Import(specifier, name) | Target::Member(specifier, _, name) => {
                (specifier, name)
            }
            Target::Local(_) => return None,
        };
        match self.resolve_status(path, specifier) {
            Resolve::Unresolved => (name != "*").then(|| name.clone()),
            Resolve::File(module) => {
                if self.target(path, target).is_some() {
                    return None;
                }
                self.barrel_unresolved(&module, name, &mut FxHashSet::default())
            }
            Resolve::External => None,
        }
    }

    fn barrel_unresolved(
        &self,
        file: &Path,
        name: &str,
        seen: &mut FxHashSet<Key>,
    ) -> Option<String> {
        if !seen.insert((file.to_path_buf(), name.to_owned())) {
            return None;
        }
        let facts = self.file(file)?;
        match facts.exports.get(name) {
            Some(Export::From(specifier, imported)) => match self.resolve_status(file, specifier) {
                Resolve::Unresolved => Some(imported.clone()),
                Resolve::File(module) => self.barrel_unresolved(&module, imported, seen),
                Resolve::External => None,
            },
            Some(_) => None,
            None => facts
                .stars
                .iter()
                .find_map(|specifier| match self.resolve_status(file, specifier) {
                    Resolve::Unresolved => (name != "*").then(|| name.to_owned()),
                    Resolve::File(module) => self.barrel_unresolved(&module, name, seen),
                    Resolve::External => None,
                }),
        }
    }
}
