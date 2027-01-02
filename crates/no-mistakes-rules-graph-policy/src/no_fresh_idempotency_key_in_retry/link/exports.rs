//! Cross-file export and local alias resolution for `Link`.

use super::super::facts::Export;
use super::{CanonicalTarget, Link};
use no_mistakes_core::codebase::dependencies::graph::ImportTarget;
use no_mistakes_core::fx::FxHashSet;
use std::path::{Path, PathBuf};

pub(super) enum Resolution {
    Visiting,
    Complete(Option<CanonicalTarget>),
}

impl Link<'_> {
    pub(super) fn resolve_import_target(
        &self,
        file: &Path,
        specifier: &str,
        imported: &str,
        member_path: &[String],
    ) -> Option<CanonicalTarget> {
        match self
            .resolve_module(file, specifier)
            .unwrap_or(ImportTarget::Unresolved)
        {
            ImportTarget::File(target_file) => {
                let base = if imported == "*" {
                    CanonicalTarget::RepoExport {
                        file: target_file,
                        export: "*".into(),
                        member_path: vec![],
                    }
                } else {
                    self.resolve_export(&target_file, imported)?
                };
                self.with_members(base, member_path)
            }
            ImportTarget::External => Some(CanonicalTarget::External {
                module: specifier.to_owned(),
                export: imported.to_owned(),
                member_path: member_path.to_vec(),
            }),
            ImportTarget::Unresolved | ImportTarget::Ambiguous => {
                self.with_members(CanonicalTarget::Uncertain(imported.to_owned()), member_path)
            }
        }
    }

    pub(super) fn resolve_local(
        &self,
        file: &Path,
        name: &str,
        member_path: &[String],
        seen: &mut FxHashSet<(PathBuf, String)>,
    ) -> Option<CanonicalTarget> {
        if !seen.insert((file.to_path_buf(), format!("local:{name}"))) {
            return None;
        }
        let facts = self.file(file)?;
        if facts.module_fns.contains_key(name) {
            return Some(CanonicalTarget::RepoExport {
                file: file.to_path_buf(),
                export: name.to_owned(),
                member_path: member_path.to_vec(),
            });
        }
        if let Some((specifier, imported)) = facts.imports.get(name) {
            return self.resolve_import_target(file, specifier, imported, member_path);
        }
        if let Some(alias) = facts.module_aliases.get(name) {
            let base = match alias {
                super::Target::ModuleLocal { name, member_path } => {
                    self.resolve_local(file, name, member_path, seen)?
                }
                _ => self.canonical_target(file, alias)?,
            };
            return self.with_members(base, member_path);
        }
        facts
            .exports
            .values()
            .any(|export| matches!(export, Export::Local(local) if local == name))
            .then(|| CanonicalTarget::RepoExport {
                file: file.to_path_buf(),
                export: name.to_owned(),
                member_path: member_path.to_vec(),
            })
    }

    pub(super) fn resolve_export(&self, file: &Path, name: &str) -> Option<CanonicalTarget> {
        let key = (file.to_path_buf(), name.to_owned());
        if let Some(entry) = self.export_cache.borrow().get(&key) {
            return match entry {
                Resolution::Complete(result) => result.clone(),
                Resolution::Visiting => {
                    self.cycle_cuts.set(self.cycle_cuts.get() + 1);
                    None
                }
            };
        }
        // A cut can hide both a candidate and a conflict. Every caller still
        // on the stack at that point has a path-dependent answer, even a hit.
        let before = self.cycle_cuts.get();
        self.export_cache
            .borrow_mut()
            .insert(key.clone(), Resolution::Visiting);
        let found = self.resolve_export_uncached(file, name);
        let mut cache = self.export_cache.borrow_mut();
        if before == self.cycle_cuts.get() {
            cache.insert(key, Resolution::Complete(found.clone()));
        } else {
            cache.remove(&key);
        }
        found
    }

    fn resolve_export_uncached(&self, file: &Path, name: &str) -> Option<CanonicalTarget> {
        let Some(facts) = self.file(file) else {
            return Some(CanonicalTarget::Uncertain(name.to_owned()));
        };
        match facts.exports.get(name) {
            Some(Export::Local(local)) => {
                self.resolve_local(file, local, &[], &mut FxHashSet::default())
            }
            Some(Export::From(spec, imported)) => {
                self.resolve_import_target(file, spec, imported, &[])
            }
            Some(Export::Namespace(spec)) => self.resolve_import_target(file, spec, "*", &[]),
            None if name == "default" => None,
            None => {
                let mut hits =
                    facts
                        .stars
                        .iter()
                        .filter_map(|spec| match self.resolve_module(file, spec) {
                            Some(ImportTarget::File(target_file)) => {
                                self.resolve_export(&target_file, name)
                            }
                            Some(ImportTarget::External) => Some(CanonicalTarget::External {
                                module: spec.clone(),
                                export: name.to_owned(),
                                member_path: Vec::new(),
                            }),
                            _ => Some(CanonicalTarget::Uncertain(name.to_owned())),
                        });
                let first = hits.next()?;
                Some(if hits.all(|other| other == first) {
                    first
                } else {
                    CanonicalTarget::Uncertain(name.to_owned())
                })
            }
        }
    }
}
