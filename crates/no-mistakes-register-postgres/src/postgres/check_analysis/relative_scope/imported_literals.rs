//! Resolve the literal lists and string types a file imports, then fill its
//! deferred SQL templates. Type annotations are static facts. A list
//! filtered at runtime also needs every importer to leave it unwritten.

use super::export_trust::{self, written_exporters};
use super::CheckFileFacts;
use crate::postgres::embedded::{
    EmbeddedSqlFileFacts, ImportKind, ImportRequest, ImportedLiterals,
};
use crate::CheckFileFactsPostgresExt as _;
use no_mistakes_core::codebase::postgres_analysis::LiteralSupport;
use no_mistakes_core::codebase::ts_source::{FileIdMap, SourceStore};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

mod follow;
use follow::{follow, Found, Resolved};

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
                // A record list keeps its literal fields when nothing resolves.
                let records = demand.requests.iter().any(|r| r.kind == ImportKind::Record);
                if records || !found.is_empty() {
                    pending.push((path.to_path_buf(), profile, records, found));
                }
            }
        }
    }
    let support = &support.facts;
    let mut string_lists = BTreeMap::<PathBuf, BTreeSet<String>>::new();
    let mut object_lists = BTreeMap::<PathBuf, BTreeSet<String>>::new();
    for (_, _, _, found) in &pending {
        for (request, found) in found {
            let lists = match (request.kind, &found.resolved) {
                (ImportKind::Filter | ImportKind::Find, Resolved::Values(_)) => &mut string_lists,
                (
                    ImportKind::Find
                    | ImportKind::Catalog
                    | ImportKind::Lookup
                    | ImportKind::Record,
                    Resolved::Rows(_),
                ) => &mut object_lists,
                _ => continue,
            };
            for (module, name) in found.modules() {
                lists
                    .entry(module.clone())
                    .or_default()
                    .insert(name.clone());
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
    for (path, profile, records, found) in pending {
        let literals = build_literals(found, &written_strings, &written_objects);
        if records || !literals.is_empty() {
            if let Some((_, facts)) = files
                .get_mut(&path)
                .and_then(|file| file.postgres_if_present_mut())
                .and_then(|postgres| postgres.embedded_sql.get_mut(profile))
            {
                let facts = std::sync::Arc::make_mut(facts);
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
    for (request, found) in found {
        let written_in = |written: &BTreeSet<PathBuf>| {
            found.modules().any(|(module, _)| written.contains(module))
        };
        let unwritten_strings = !written_in(written_strings);
        let unwritten_objects = !written_in(written_objects);
        match (request.kind, found.resolved) {
            (
                ImportKind::Type | ImportKind::Query | ImportKind::Const,
                Resolved::Values(values),
            ) => {
                literals.insert(&request, values);
            }
            (ImportKind::Filter | ImportKind::Find, Resolved::Values(values))
                if unwritten_strings =>
            {
                literals.insert(&request, values);
            }
            (
                ImportKind::Find | ImportKind::Catalog | ImportKind::Lookup | ImportKind::Record,
                Resolved::Rows(rows),
            ) if unwritten_objects => {
                literals.insert_rows(&request, rows);
            }
            _ => {}
        }
    }
    literals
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

#[cfg(test)]
mod tests;
