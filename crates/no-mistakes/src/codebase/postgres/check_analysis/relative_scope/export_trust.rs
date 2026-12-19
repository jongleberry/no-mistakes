//! Accept a file's trusted projection only when no importer can write its
//! exported literal lists. A file that cannot be read or parsed refuses.

use super::CheckFileFacts;
use crate::codebase::ts_source::{FileIdMap, SourceStore};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

pub(super) mod importer;
mod reads;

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
    let written = written_exporters(files, sources, &exporters, false, &resolve);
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

/// Exporters with at least one importer not proven to leave the lists alone.
pub(super) fn written_exporters(
    files: &FileIdMap<CheckFileFacts>,
    sources: &SourceStore,
    exporters: &BTreeMap<PathBuf, BTreeSet<String>>,
    strings: bool,
    resolve: &impl Fn(&str, &Path) -> Option<PathBuf>,
) -> BTreeSet<PathBuf> {
    let mut written = BTreeSet::new();
    for path in sources.inventory().paths().iter() {
        if !crate::codebase::dependencies::extract::is_indexable(path) {
            continue;
        }
        let Ok(source) = sources.read_source_path(path) else {
            written.extend(exporters.keys().cloned());
            continue;
        };
        // Every edge spells one of these words.
        if !["import", "export", "require("]
            .iter()
            .any(|word| source.contains(word))
        {
            continue;
        }
        // The parsed specifier list narrows the files to parse again. An empty
        // list can mean the facts failed, and it can omit `require` forms.
        let listed = files
            .get(path)
            .map(|file| &file.ts.imports)
            .filter(|imports| !imports.is_empty() && !source.contains("require("));
        let found: Option<BTreeSet<PathBuf>> = listed.map(|imports| {
            imports
                .iter()
                .filter_map(|import| resolve(&import.specifier, path))
                .collect()
        });
        let targets: Vec<importer::Exporter<'_>> = exporters
            .iter()
            .filter(|(target, _)| *target != path)
            .filter(|(target, _)| found.as_ref().is_none_or(|found| found.contains(*target)))
            .collect();
        if !targets.is_empty() {
            written.extend(importer::written_by(
                path, &source, &targets, strings, resolve,
            ));
        }
    }
    written
}
