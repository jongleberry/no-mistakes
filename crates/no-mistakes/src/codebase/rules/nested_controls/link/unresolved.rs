//! Unresolved imports and unselected files that may hide component uses.

use super::found::Found;
use super::{Key, Link};
use crate::codebase::check_facts::CheckFileFacts;
use crate::codebase::dependencies::extract::{ImportKind, ImportedBindingKind};
use crate::codebase::dependencies::graph::ImportTarget;
use crate::codebase::rules::nested_controls::extract::{Export, Target};
use crate::codebase::ts_source::facts::TsFileFacts;
use crate::codebase::workspace_resolution::WorkspaceLoadKind;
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
        let mut load = WorkspaceLoadKind::Import;
        for kind in [ImportKind::Static, ImportKind::Dynamic, ImportKind::Require] {
            match graph.import_target_for_kind(file, specifier, kind) {
                Some(ImportTarget::File(path)) => return Resolve::File(path.clone()),
                Some(ImportTarget::Unresolved | ImportTarget::Ambiguous) => {
                    seen = true;
                    unresolved = true;
                }
                Some(ImportTarget::External) => {
                    seen = true;
                    load = WorkspaceLoadKind::from(kind);
                }
                None => {}
            }
        }
        let undeclared = self
            .workspace
            .as_deref()
            .is_some_and(|workspace| workspace.specifier_is_undeclared(specifier, file, load));
        if unresolved || (!seen && self.file(file).is_none()) || undeclared {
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
    ) -> Vec<crate::codebase::rules::nested_controls::extract::DynamicLoad> {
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
                return reread
                    .dynamic_loads
                    .iter()
                    .map(|load| crate::codebase::rules::nested_controls::extract::DynamicLoad {
                        line: load.line,
                        prefix: load.prefix.clone(),
                    })
                    .collect();
            }
        }
        if file_facts.parse_error.is_some() {
            self.collect_unparsed_imports(path, &file_facts.ts, found, unresolved_names);
        }
        Vec::new()
    }

    fn collect_unparsed_imports(
        &self,
        path: &Path,
        ts: &TsFileFacts,
        found: &mut Found,
        unresolved_names: &mut FxHashSet<String>,
    ) {
        for binding in ts.imported_bindings.iter().filter(|b| !b.is_type_only) {
            let name = match binding.kind {
                ImportedBindingKind::Default => "default",
                ImportedBindingKind::Named => &binding.imported,
                ImportedBindingKind::Namespace => "*",
            };
            let target = Target::Import(binding.specifier.clone(), name.to_owned());
            self.value(path, &target, found, unresolved_names);
            if let Some(name) = self.unresolved_name(path, &target) {
                unresolved_names.insert(name);
            }
        }
    }

    pub(super) fn unresolved_name(&self, path: &Path, target: &Target) -> Option<String> {
        let (specifier, name, namespace) = match target {
            Target::Local(local) => {
                return self
                    .target(path, target)
                    .is_none()
                    .then(|| self.local_unresolved(path, local, &mut FxHashSet::default()))
                    .flatten();
            }
            Target::Import(specifier, name) => (specifier, name, None),
            Target::Member(specifier, namespace, name) => (specifier, name, Some(namespace)),
        };
        match self.resolve_status(path, specifier) {
            Resolve::Unresolved => (name != "*").then(|| name.clone()),
            Resolve::File(module) if self.target(path, target).is_none() => match namespace {
                Some(ns) => self.namespace_unresolved(&module, ns, name, &mut FxHashSet::default()),
                None => self.barrel_unresolved(&module, name, &mut FxHashSet::default()),
            },
            Resolve::File(_) | Resolve::External => None,
        }
    }

    pub(super) fn follow_unresolved(
        &self,
        file: &Path,
        specifier: &str,
        imported: &str,
        seen: &mut FxHashSet<Key>,
    ) -> Option<String> {
        match self.resolve_status(file, specifier) {
            Resolve::Unresolved => (imported != "*").then(|| imported.to_owned()),
            Resolve::File(module) => self.barrel_unresolved(&module, imported, seen),
            Resolve::External => None,
        }
    }

    pub(super) fn barrel_unresolved(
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
            Some(Export::From(specifier, imported)) => {
                self.follow_unresolved(file, specifier, imported, seen)
            }
            Some(Export::Local(local)) => self.local_unresolved(file, local, seen),
            Some(_) => None,
            None => facts
                .stars
                .iter()
                .find_map(|specifier| self.follow_unresolved(file, specifier, name, seen)),
        }
    }
}
