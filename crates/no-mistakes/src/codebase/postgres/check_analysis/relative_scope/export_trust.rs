//! Accept a file's trusted projection only when no importer can write its
//! exported literal lists. A file that cannot be read or parsed refuses.

use super::CheckFileFacts;
use crate::codebase::ts_source::{FileIdMap, SourceStore};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

mod importer;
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
    let written = written_exporters(files, sources, &exporters, &resolve);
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
fn written_exporters(
    files: &FileIdMap<CheckFileFacts>,
    sources: &SourceStore,
    exporters: &BTreeMap<PathBuf, BTreeSet<String>>,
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
        // Parsed files list their specifiers. Others, and `require` forms the
        // list can omit, are parsed to find out.
        let targets: Vec<&PathBuf> = match files.get(path) {
            Some(file) if !source.contains("require") => {
                let found: BTreeSet<PathBuf> = file
                    .ts
                    .imports
                    .iter()
                    .filter_map(|import| resolve(&import.specifier, path))
                    .collect();
                exporters
                    .keys()
                    .filter(|key| found.contains(*key))
                    .collect()
            }
            _ => exporters.keys().collect(),
        };
        for target in targets {
            if target == path {
                continue;
            }
            let reaches = |specifier: &str| resolve(specifier, path).as_ref() == Some(target);
            if !importer::leaves_unwritten(path, &source, &exporters[target], &reaches) {
                written.insert(target.clone());
            }
        }
    }
    written
}
