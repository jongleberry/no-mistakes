//! Accept a file's trusted projection only when no importer can write its
//! exported literal lists. A module without evidence, such as one that does
//! not parse, refuses.

use super::CheckFileFacts;
use crate::postgres::check_analysis::file::importer_evidence::Evidence;
use crate::postgres::embedded::{ExportedLiterals, ImportKind};
use crate::CheckFileFactsPostgresExt as _;
use no_mistakes_core::codebase::ts_source::{FileIdMap, SourceStore};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

pub(super) fn has_candidates(files: &FileIdMap<CheckFileFacts>) -> bool {
    files.into_iter().any(|(_, file)| {
        file.postgres()
            .embedded_sql
            .iter()
            .any(|(_, embedded)| embedded.pending_relative.export_trust.is_some())
    })
}

pub(super) fn project(
    files: &mut FileIdMap<CheckFileFacts>,
    sources: &SourceStore,
    support: &FileIdMap<CheckFileFacts>,
    resolve: impl Fn(&str, &Path) -> Option<PathBuf>,
) {
    let mut exporters = BTreeMap::<PathBuf, BTreeSet<String>>::new();
    for (path, file) in &*files {
        for (_, embedded) in &file.postgres().embedded_sql {
            if let Some(trust) = &embedded.pending_relative.export_trust {
                let names = exporters.entry(path.to_path_buf()).or_default();
                names.extend(trust.names.iter().cloned());
            }
        }
    }
    if exporters.is_empty() {
        return;
    }
    let written = written_exporters(files, sources, support, &exporters, false, &resolve);
    for path in exporters.keys() {
        let Some(postgres) = files
            .get_mut(path)
            .and_then(|file| file.postgres_if_present_mut())
        else {
            continue;
        };
        for (_, embedded) in &mut postgres.embedded_sql {
            if embedded.pending_relative.export_trust.is_none() {
                continue;
            }
            if let Some(trust) = std::sync::Arc::make_mut(embedded)
                .pending_relative
                .export_trust
                .take()
            {
                if !written.contains(path) {
                    *embedded = trust.facts.into();
                }
            }
        }
    }
}

/// Exporters with at least one importer not proven to leave the lists alone. A
/// module the fact pass gathered no evidence for could be any of them.
pub(super) fn written_exporters(
    files: &FileIdMap<CheckFileFacts>,
    sources: &SourceStore,
    support: &FileIdMap<CheckFileFacts>,
    exporters: &BTreeMap<PathBuf, BTreeSet<String>>,
    strings: bool,
    resolve: &impl Fn(&str, &Path) -> Option<PathBuf>,
) -> BTreeSet<PathBuf> {
    let mut written = BTreeSet::new();
    // The written names of each written module, and each skipped re-export as
    // `(barrel, exported name, source, original name)`.
    let mut names_written = BTreeSet::<(PathBuf, Option<String>)>::new();
    let mut forwards = Vec::new();
    let paths = sources.inventory().paths();
    let evidence_of = |path: &Path| {
        files
            .get(path)
            .or_else(|| support.get(path))
            .and_then(|file| file.postgres().importer_evidence.as_ref())
    };
    // A module that re-exports a list is an exporter of it, whether or not a
    // query imports through it: its own importers can write the list.
    let exporters = &reexporting(&paths, exporters, &evidence_of, resolve);
    for path in paths.iter() {
        if !no_mistakes_core::codebase::dependencies::extract::is_indexable(path) {
            continue;
        }
        let Some(evidence) = evidence_of(path) else {
            written.extend(exporters.keys().cloned());
            continue;
        };
        for hazard in evidence
            .hazards
            .iter()
            .filter(|h| !strings || h.strings_too)
        {
            let Some(target) = resolve(&hazard.specifier, path) else {
                continue;
            };
            // A re-export on the way to a list writes nothing itself: the module
            // is an exporter too, so its own importers are checked, and a write
            // of its name is carried back to the source below.
            if let Some(exported) = hazard.forwards_as.as_ref().filter(|exported| {
                exporters
                    .get(path)
                    .is_some_and(|names| names.contains(*exported))
            }) {
                if let Some(original) = &hazard.name {
                    forwards.push((path, exported, target, original));
                    continue;
                }
            }
            // A trusted local projection may contain both objects and strings.
            // Only a declared literal string tuple can use the weaker read proof.
            if hazard.observed
                && hazard.name.as_ref().is_some_and(|name| {
                    matches!(
                        files
                            .get(&target)
                            .or_else(|| support.get(&target))
                            .and_then(|file| file.postgres().importer_evidence.as_ref())
                            .and_then(|facts| facts.literals.get(name, ImportKind::Query)),
                        Some(ExportedLiterals::Values(_))
                    )
                })
            {
                continue;
            }
            let reached = exporters
                .get(&target)
                .is_some_and(|names| hazard.name.as_ref().is_none_or(|name| names.contains(name)));
            if reached && target != *path {
                written.insert(target.clone());
                names_written.insert((target, hazard.name.clone()));
            }
        }
    }
    // Repeat so that a write crosses a chain of barrels in any order. It ends
    // because each round that continues adds a name.
    let mut changed = true;
    while changed {
        changed = false;
        for (barrel, exported, source, original) in &forwards {
            let reached = [Some((*exported).clone()), None]
                .into_iter()
                .any(|name| names_written.contains(&(barrel.to_path_buf(), name)));
            if reached && names_written.insert((source.clone(), Some((*original).clone()))) {
                written.insert(source.clone());
                changed = true;
            }
        }
    }
    written
}

/// `exporters` and every module that re-exports one of their names, to a fixed
/// point so that a chain of barrels counts in any order.
fn reexporting<'e>(
    paths: &[PathBuf],
    exporters: &BTreeMap<PathBuf, BTreeSet<String>>,
    evidence_of: &impl Fn(&Path) -> Option<&'e Evidence>,
    resolve: &impl Fn(&str, &Path) -> Option<PathBuf>,
) -> BTreeMap<PathBuf, BTreeSet<String>> {
    let mut reexports = Vec::new();
    for path in paths {
        for hazard in evidence_of(path).into_iter().flat_map(|e| &e.hazards) {
            if let (Some(exported), Some(original)) = (&hazard.forwards_as, &hazard.name) {
                if let Some(target) = resolve(&hazard.specifier, path) {
                    reexports.push((path, exported, target, original));
                }
            }
        }
    }
    let mut all = exporters.clone();
    let mut changed = true;
    while changed {
        changed = false;
        for (barrel, exported, source, original) in &reexports {
            if all
                .get(source)
                .is_some_and(|names| names.contains(*original))
            {
                let names = all.entry(barrel.to_path_buf()).or_default();
                changed |= names.insert((*exported).clone());
            }
        }
    }
    all
}
