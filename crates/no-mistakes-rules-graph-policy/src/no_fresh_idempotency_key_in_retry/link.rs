//! Cross-file target resolution via `DepGraph` and `ResolvedModules`.

mod exports;
mod match_target;
mod uncertain;

use super::facts::{FileFacts, FnId, Target};
use super::options::{CompiledOptions, ProducerTarget, RetryTarget};
use no_mistakes_core::codebase::check_facts::CheckFactMap;
use no_mistakes_core::codebase::dependencies::extract::ImportKind;
use no_mistakes_core::codebase::dependencies::graph::{DepGraph, ImportTarget};
use no_mistakes_core::codebase::rules::host::ResolvedModules;
use no_mistakes_core::codebase::ts_resolver::normalize_path;
use no_mistakes_core::fx::{FxHashMap, FxHashSet};
use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum CanonicalTarget {
    Global(String),
    Uncertain(String),
    RepoExport {
        file: PathBuf,
        export: String,
        member_path: Vec<String>,
    },
    External {
        module: String,
        export: String,
        member_path: Vec<String>,
    },
}

pub(super) struct Link<'a> {
    facts: &'a CheckFactMap,
    graph: &'a DepGraph,
    resolved: &'a ResolvedModules,
    pub(super) options: &'a CompiledOptions,
    export_cache: RefCell<FxHashMap<(PathBuf, String), exports::Resolution>>,
    cycle_cuts: Cell<usize>,
}

impl<'a> Link<'a> {
    pub(super) fn new(
        facts: &'a CheckFactMap,
        graph: &'a DepGraph,
        resolved: &'a ResolvedModules,
        options: &'a CompiledOptions,
    ) -> Self {
        Self {
            facts,
            graph,
            resolved,
            options,
            export_cache: RefCell::default(),
            cycle_cuts: Cell::default(),
        }
    }

    pub(super) fn file(&self, path: &Path) -> Option<&'a FileFacts> {
        let entry = self.facts.ts.get(path)?;
        entry.retry_idempotency.as_deref()?.downcast_ref()
    }

    pub(super) fn is_parse_error(&self, path: &Path) -> Option<&'a str> {
        self.facts.ts.get(path)?.parse_error.as_deref()
    }

    pub(super) fn canonical_target(&self, file: &Path, target: &Target) -> Option<CanonicalTarget> {
        match target {
            Target::Immediate(_) | Target::Local(_) => None,
            Target::Global(path) => Some(CanonicalTarget::Global(path.clone())),
            Target::Import {
                specifier,
                imported,
                member_path,
            } => self.resolve_import_target(file, specifier, imported, member_path),
            Target::ModuleLocal { name, member_path } => {
                let mut seen = FxHashSet::default();
                self.resolve_local(file, name, member_path, &mut seen)
            }
        }
    }

    pub(super) fn match_retry(&self, file: &Path, target: &Target) -> Option<&'a RetryTarget> {
        let canonical = self.canonical_target(file, target)?;
        self.options.retries.iter().find(|retry| {
            self.matches_module_export(file, &canonical, &retry.module, &retry.export)
        })
    }

    pub(super) fn match_producer(
        &self,
        file: &Path,
        target: &Target,
    ) -> Option<&'a ProducerTarget> {
        let canonical = self.canonical_target(file, target)?;
        self.options
            .producers
            .iter()
            .find(|producer| match producer {
                ProducerTarget::Global(expected) => {
                    matches!(&canonical, CanonicalTarget::Global(actual) if actual == expected)
                }
                ProducerTarget::Module { module, export } => {
                    self.matches_module_export(file, &canonical, module, export)
                }
            })
    }

    pub(super) fn resolve_fn(&self, file: &Path, target: &Target) -> Option<(PathBuf, FnId)> {
        if let Target::Immediate(id) = target {
            return Some((file.to_path_buf(), *id));
        }
        if let Target::Local(symbol) = target {
            return Some((file.to_path_buf(), *self.file(file)?.local_fns.get(symbol)?));
        }
        let CanonicalTarget::RepoExport {
            file: target_file,
            export,
            member_path,
        } = self.canonical_target(file, target)?
        else {
            return None;
        };
        if !member_path.is_empty() {
            return None;
        }
        let id = self.file(&target_file)?.module_fns.get(&export).copied()?;
        Some((target_file, id))
    }

    pub(super) fn resolve_module(
        &self,
        file: &Path,
        specifier: &str,
    ) -> Option<ImportTarget<PathBuf>> {
        for kind in [ImportKind::Static, ImportKind::Require, ImportKind::Dynamic] {
            if let Some(target) = self.graph.runtime_import_target(file, specifier, kind) {
                return Some(match target {
                    ImportTarget::File(path) => ImportTarget::File(normalize_path(path)),
                    ImportTarget::External => ImportTarget::External,
                    ImportTarget::Unresolved => ImportTarget::Unresolved,
                    ImportTarget::Ambiguous => ImportTarget::Ambiguous,
                });
            }
        }
        None
    }
}
