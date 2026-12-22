//! Resolve the literal lists and string types a file imports, then fill its
//! deferred SQL templates. Type annotations are static facts. A list
//! filtered at runtime also needs every importer to leave it unwritten.

use super::export_trust::{self, written_exporters};
use super::CheckFileFacts;
use crate::codebase::postgres::embedded::{
    EmbeddedSqlFileFacts, ExportedLiterals, ImportKind, ImportRequest, ImportedLiterals,
};
use crate::codebase::postgres_analysis::LiteralSupport;
use crate::codebase::ts_source::{FileIdMap, SourceStore};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

/// Re-exports followed before giving up.
const DEPTH: u8 = 8;

/// The resolved payload for an imported name.
enum Resolved {
    Values(Vec<String>),
    Rows(Vec<BTreeMap<String, String>>),
}

/// The module that declares an imported name, and its members.
type Found = (PathBuf, String, Resolved);

pub(super) fn has_candidates(files: &FileIdMap<CheckFileFacts>) -> bool {
    files.into_iter().any(|(_, file)| {
        file.postgres()
            .embedded_sql
            .iter()
            .any(|(_, embedded)| embedded.pending_relative.imports.is_some())
    })
}

pub(super) fn project(
    files: &mut FileIdMap<CheckFileFacts>,
    sources: &SourceStore,
    mut support: LiteralSupport<'_>,
    resolve: impl Fn(&str, &Path) -> Option<PathBuf>,
) {
    let mut pending = Vec::new();
    for (path, file) in &*files {
        for (profile, (_, embedded)) in file.postgres().embedded_sql.iter().enumerate() {
            if let Some(demand) = &embedded.pending_relative.imports {
                let found: Vec<(ImportRequest, Found)> = demand
                    .requests
                    .iter()
                    .filter_map(|request| {
                        let found = follow(files, &mut support, path, request, &resolve)?;
                        Some((request.clone(), found))
                    })
                    .collect();
                if !found.is_empty() {
                    pending.push((path.to_path_buf(), profile, found));
                }
            }
        }
    }
    let support = &support.facts;
    let mut string_lists = BTreeMap::<PathBuf, BTreeSet<String>>::new();
    let mut object_lists = BTreeMap::<PathBuf, BTreeSet<String>>::new();
    for (_, _, found) in &pending {
        for (request, (origin, name, resolved)) in found {
            match (request.kind, resolved) {
                (ImportKind::Filter | ImportKind::Find, Resolved::Values(_)) => {
                    string_lists
                        .entry(origin.clone())
                        .or_default()
                        .insert(name.clone());
                }
                (ImportKind::Find, Resolved::Rows(_)) => {
                    object_lists
                        .entry(origin.clone())
                        .or_default()
                        .insert(name.clone());
                }
                _ => {}
            }
        }
    }
    let written_strings = if string_lists.is_empty() {
        BTreeSet::new()
    } else {
        written_exporters(files, sources, support, &string_lists, true, &resolve)
    };
    let written_objects = if object_lists.is_empty() {
        BTreeSet::new()
    } else {
        written_exporters(files, sources, support, &object_lists, false, &resolve)
    };
    for (path, profile, found) in pending {
        let literals = build_literals(found, &written_strings, &written_objects);
        if !literals.is_empty() {
            if let Some((_, facts)) = files
                .get_mut(&path)
                .and_then(|file| file.postgres_if_present_mut())
                .and_then(|postgres| postgres.embedded_sql.get_mut(profile))
            {
                fill(facts, &literals);
                if let Some(trust) = &mut facts.pending_relative.export_trust {
                    fill(&mut trust.facts, &literals);
                }
            }
        }
    }
    export_trust::project(files, sources, support, resolve);
}

fn build_literals(
    found: Vec<(ImportRequest, Found)>,
    written_strings: &BTreeSet<PathBuf>,
    written_objects: &BTreeSet<PathBuf>,
) -> ImportedLiterals {
    let mut literals = ImportedLiterals::default();
    for (request, (origin, _, resolved)) in found {
        match (request.kind, resolved) {
            (
                ImportKind::Type | ImportKind::Query | ImportKind::Const,
                Resolved::Values(values),
            ) => {
                literals.insert(&request, values);
            }
            (ImportKind::Filter | ImportKind::Find, Resolved::Values(values))
                if !written_strings.contains(&origin) =>
            {
                literals.insert(&request, values);
            }
            (ImportKind::Find, Resolved::Rows(rows)) if !written_objects.contains(&origin) => {
                literals.insert_rows(&request, rows);
            }
            _ => {}
        }
    }
    literals
}

/// Join what the fact pass read from each module along the re-export chain.
fn follow(
    files: &FileIdMap<CheckFileFacts>,
    support: &mut LiteralSupport<'_>,
    from: &Path,
    request: &ImportRequest,
    resolve: &impl Fn(&str, &Path) -> Option<PathBuf>,
) -> Option<Found> {
    let mut path = resolve(&request.specifier, from)?;
    let mut name = request.imported.clone();
    for _ in 0..DEPTH {
        let evidence = files
            .get(&path)
            .or_else(|| {
                if !support.facts.contains_key(&path) {
                    let facts = (support.load)(&path)?;
                    support.facts.insert(path.clone(), facts);
                }
                support.facts.get(&path)
            })?
            .postgres()
            .importer_evidence
            .as_ref()?;
        match evidence.literals.get(&name, request.kind)? {
            ExportedLiterals::Values(values) => {
                return Some((path, name, Resolved::Values(values.clone())));
            }
            ExportedLiterals::Rows(rows) => {
                return Some((path, name, Resolved::Rows(rows.clone())));
            }
            ExportedLiterals::Follow {
                specifier,
                name: next,
            } => {
                path = resolve(specifier, &path)?;
                name = next.clone();
            }
        }
    }
    None
}

fn fill(facts: &mut EmbeddedSqlFileFacts, literals: &ImportedLiterals) {
    for call in facts
        .calls
        .iter_mut()
        .chain(facts.pending_relative.calls.iter_mut().map(|p| &mut p.call))
    {
        call.resolve_imports(literals);
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;
