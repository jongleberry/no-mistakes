//! Resolve the literal lists and string types a file imports, then walk that
//! file again with their members. Type annotations are static facts. A list
//! filtered at runtime also needs every importer to leave it unwritten.

use super::export_trust::{self, written_exporters};
use super::CheckFileFacts;
use crate::codebase::postgres::check_analysis::file::importer_evidence::writes_own;
use crate::codebase::postgres::embedded::{
    exported_literals, extract_with_scope_demand, retain_unproven_spans, scoped_bindings,
    EmbeddedSqlFileFacts, ExportedLiterals, ImportDemand, ImportKind, ImportRequest,
    ImportedLiterals, SqlProjectionDemand,
};
use crate::codebase::ts_source::{FileIdMap, SourceStore};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

/// Re-exports followed before giving up.
const DEPTH: u8 = 8;

/// The module that declares an imported name, and its members.
type Found = (PathBuf, String, Vec<String>);

/// What each module exports, so a run parses it once per name and use.
type Exports = BTreeMap<(PathBuf, String, ImportKind), Option<ExportedLiterals>>;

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
    let mut exports = Exports::new();
    for (path, file) in &*files {
        for (profile, (_, embedded)) in file.postgres().embedded_sql.iter().enumerate() {
            if let Some(demand) = &embedded.pending_relative.imports {
                let found: Vec<(ImportRequest, Found)> = demand
                    .requests
                    .iter()
                    .filter_map(|request| {
                        let found = follow(sources, &mut exports, path, request, &resolve)?;
                        Some((request.clone(), found))
                    })
                    .collect();
                if !found.is_empty() {
                    pending.push((path.to_path_buf(), profile, demand.clone(), found));
                }
            }
        }
    }
    let mut lists = BTreeMap::<PathBuf, BTreeSet<String>>::new();
    for (_, _, _, found) in &pending {
        for (request, (origin, name, _)) in found {
            if request.kind == ImportKind::Filter {
                lists
                    .entry(origin.clone())
                    .or_default()
                    .insert(name.clone());
            }
        }
    }
    let written = if lists.is_empty() {
        BTreeSet::new()
    } else {
        written_exporters(files, sources, &lists, true, &resolve)
    };
    for (path, profile, demand, found) in pending {
        let mut literals = ImportedLiterals::default();
        for (request, (origin, _, values)) in found {
            if request.kind != ImportKind::Filter || !written.contains(&origin) {
                literals.insert(&request, values);
            }
        }
        if !literals.is_empty() {
            rewalk(files, sources, &path, profile, &demand, &literals);
        }
    }
    // After the second walk, which may offer a new trusted projection.
    export_trust::project(files, sources, resolve);
}

fn follow(
    sources: &SourceStore,
    exports: &mut Exports,
    from: &Path,
    request: &ImportRequest,
    resolve: &impl Fn(&str, &Path) -> Option<PathBuf>,
) -> Option<Found> {
    let mut path = resolve(&request.specifier, from)?;
    let mut name = request.imported.clone();
    for _ in 0..DEPTH {
        let exported = exports
            .entry((path.clone(), name.clone(), request.kind))
            .or_insert_with(|| read_export(sources, &path, &name, request.kind))
            .clone()?;
        match exported {
            ExportedLiterals::Values(values) => {
                return Some((path, name, values));
            }
            ExportedLiterals::Follow {
                specifier,
                name: next,
            } => {
                path = resolve(&specifier, &path)?;
                name = next;
            }
        }
    }
    None
}

fn read_export(
    sources: &SourceStore,
    path: &Path,
    name: &str,
    kind: ImportKind,
) -> Option<ExportedLiterals> {
    let source = sources.read_source_path(path).ok()?;
    let exported = crate::ast::with_program(path, &source, |program, _| {
        exported_literals(program, &source, name, kind)
    })
    .ok()??;
    // A filtered list is a runtime value, which its own module may write.
    let written = kind == ImportKind::Filter
        && matches!(exported, ExportedLiterals::Values(_))
        && writes_own(path, &source, name);
    (!written).then_some(exported)
}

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
