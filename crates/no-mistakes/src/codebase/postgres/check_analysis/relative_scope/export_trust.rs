//! Accept a file's trusted projection only when no importer can write its
//! exported literal lists. A module without evidence, such as one that does
//! not parse, refuses.

use super::CheckFileFacts;
use crate::codebase::postgres::embedded::{ExportedLiterals, ImportKind};
use crate::codebase::ts_source::{FileIdMap, SourceStore};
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
            if let Some(trust) = embedded.pending_relative.export_trust.take() {
                if !written.contains(path) {
                    *embedded = trust.facts;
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
    for path in sources.inventory().paths().iter() {
        if !crate::codebase::dependencies::extract::is_indexable(path) {
            continue;
        }
        let evidence = files
            .get(path)
            .or_else(|| support.get(path))
            .and_then(|file| file.postgres().importer_evidence.as_ref());
        let Some(evidence) = evidence else {
            written.extend(exporters.keys().cloned());
            continue;
        };
        for hazard in evidence
            .hazards
            .iter()
            .filter(|h| !strings || h.strings_too)
        {
            // A re-export on the way to a list writes nothing: the module is an
            // exporter too, so its own importers are checked.
            if hazard.forwards_as.as_ref().is_some_and(|name| {
                exporters
                    .get(path)
                    .is_some_and(|names| names.contains(name))
            }) {
                continue;
            }
            let Some(target) = resolve(&hazard.specifier, path) else {
                continue;
            };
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
                written.insert(target);
            }
        }
    }
    written
}
