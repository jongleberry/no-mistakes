//! Resolve the literal lists and string types a file imports, then walk that
//! file again with their members. Type annotations are static facts. A list
//! filtered at runtime also needs every importer to leave it unwritten.

use super::export_trust::{self, written_exporters};
use super::CheckFileFacts;
use crate::codebase::postgres::embedded::{
    extract_with_scope_demand, retain_unproven_spans, scoped_bindings, EmbeddedSqlFileFacts,
    ExportedLiterals, ImportDemand, ImportKind, ImportRequest, ImportedLiterals,
    SqlProjectionDemand,
};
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
                        let found = follow(files, path, request, &resolve)?;
                        Some((request.clone(), found))
                    })
                    .collect();
                if !found.is_empty() {
                    pending.push((path.to_path_buf(), profile, demand.clone(), found));
                }
            }
        }
    }
    let mut string_lists = BTreeMap::<PathBuf, BTreeSet<String>>::new();
    let mut object_lists = BTreeMap::<PathBuf, BTreeSet<String>>::new();
    for (_, _, _, found) in &pending {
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
        written_exporters(files, sources, &string_lists, true, &resolve)
    };
    let written_objects = if object_lists.is_empty() {
        BTreeSet::new()
    } else {
        written_exporters(files, sources, &object_lists, false, &resolve)
    };
    for (path, profile, demand, found) in pending {
        let mut literals = ImportedLiterals::default();
        for (request, (origin, _, resolved)) in found {
            match (request.kind, resolved) {
                (ImportKind::Type | ImportKind::Query, Resolved::Values(values)) => {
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
        if !literals.is_empty() {
            rewalk(files, sources, &path, profile, &demand, &literals);
        }
    }
    // After the second walk, which may offer a new trusted projection.
    export_trust::project(files, sources, resolve);
}

/// Join what the fact pass read from each module along the re-export chain.
fn follow(
    files: &FileIdMap<CheckFileFacts>,
    from: &Path,
    request: &ImportRequest,
    resolve: &impl Fn(&str, &Path) -> Option<PathBuf>,
) -> Option<Found> {
    let mut path = resolve(&request.specifier, from)?;
    let mut name = request.imported.clone();
    for _ in 0..DEPTH {
        let evidence = files.get(&path)?.postgres().importer_evidence.as_ref()?;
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

/// The one parse outside the fact pass, allowed by `crates/AGENTS.md`: an
/// importing file is walked again once its imports have members.
fn rewalk(
    files: &mut FileIdMap<CheckFileFacts>,
    sources: &SourceStore,
    path: &Path,
    profile: usize,
    demand: &ImportDemand,
    literals: &ImportedLiterals,
) {
    let Some((options, facts)) = files
        .get_mut(path)
        .and_then(|file| file.postgres_if_present_mut())
        .and_then(|postgres| postgres.embedded_sql.get_mut(profile))
    else {
        return;
    };
    let Ok(source) = sources.read_source_path(path) else {
        return;
    };
    let walked = crate::ast::with_program(path, &source, |program, _| {
        let mut scoped = scoped_bindings::collect(program, options);
        let demand = SqlProjectionDemand {
            exact_sql_origins: demand.exact_sql_origins,
            ratchet_member_sql: demand.ratchet_member_sql,
            imported: Some(literals),
            ..Default::default()
        };
        extract_with_scope_demand(path, program, &source, options, demand, &mut scoped)
    });
    let Ok(mut walked) = walked else {
        return;
    };
    if let Some(trust) = &mut walked.pending_relative.export_trust {
        keep_scans(&mut trust.facts, facts, &source);
    }
    keep_scans(&mut walked, facts, &source);
    *facts = walked;
}

/// The rule selection the first walk applied to this file.
fn keep_scans(walked: &mut EmbeddedSqlFileFacts, first: &EmbeddedSqlFileFacts, source: &str) {
    walked.postgres_rule_ids = first.postgres_rule_ids.clone();
    walked.record_unproven_spans = first.record_unproven_spans;
    if !walked.record_unproven_spans {
        walked.unproven_member_queries.clear();
    }
    retain_unproven_spans(walked, source);
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;
