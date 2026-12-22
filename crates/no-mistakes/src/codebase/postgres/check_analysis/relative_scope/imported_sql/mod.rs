//! Completes executor SQL that is built from imported helpers.
//!
//! The per-file pass recorded each such call with a private hole where the
//! helper's SQL goes, and summarized every helper it declares. Here the
//! request resolver names the module behind each imported helper, re-exports
//! are followed, and the helper's summary fills the hole. Nothing is read or
//! parsed again, and an unproven link leaves the call `Dynamic`.

use super::CheckFileFacts;
use crate::codebase::check_facts::sql_source_prerequisites::{
    SqlProjection, SqlSourceKey, SqlSourcePrerequisites,
};
use crate::codebase::postgres::{
    splice_imported_sql_grouped, EmbeddedSqlCall, EmbeddedSqlOptions, PendingImportedSql,
    MAX_EMBEDDED_SQL_VARIANTS, MAX_FROZEN_OBJECT_SQL_VARIANTS,
};
use crate::codebase::ts_source::FileIdMap;
use crate::fx::FxHashMap;
use locate::Locator;
use program::Shared;
use std::path::{Path, PathBuf};

mod constants;
mod inventory_helpers;
mod locate;
mod lock_helpers;
mod members;
mod program;

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod const_records_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod hasown_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod namespace_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod plain_clause_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod reopen_shapes_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod scalar_records_tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;

pub(super) fn has_candidates(files: &FileIdMap<CheckFileFacts>) -> bool {
    files.into_iter().any(|(_, file)| {
        let pg = file.postgres();
        !pg.sql_identifier_syntax.member_imports.is_empty()
            || pg.embedded_sql.iter().any(|(_, e)| {
                !e.pending_imported.is_empty()
                    || !e.imported_lock_helpers.is_empty()
                    || !e.inventory_helper_invocations.is_empty()
            })
    })
}

/// A completed call and where it goes: file, profile index, original span.
type Completed = (PathBuf, usize, (u32, u32), EmbeddedSqlCall, Vec<u32>);
type LockCompleted = (PathBuf, usize, (u32, u32), Vec<EmbeddedSqlCall>);
type CompletedBatch = (
    Vec<Completed>,
    Vec<(PathBuf, SqlSourcePrerequisites)>,
    Vec<LockCompleted>,
    lock_helpers::Definitions,
    lock_helpers::Invalidations,
);

pub(super) fn project(
    files: &mut FileIdMap<CheckFileFacts>,
    mut resolve: impl FnMut(&str, &Path) -> Option<PathBuf>,
) {
    members::project(files, &mut resolve);
    let (completed, prerequisites, locks, definitions, invalidations) =
        complete(files, &mut resolve);
    for ((path, profile), spans) in definitions {
        let embedded = &mut files.get_mut(&path).unwrap().postgres_mut().embedded_sql[profile].1;
        for (call, span) in embedded.calls.iter_mut().zip(&embedded.call_spans) {
            call.helper_definition |= spans.contains(span);
        }
    }
    for (path, profile, span, calls) in locks {
        let embedded = &mut files.get_mut(&path).unwrap().postgres_mut().embedded_sql[profile].1;
        for call in calls {
            embedded.calls.push(call);
            embedded.call_spans.push(span);
        }
        embedded.imported_lock_helpers.clear();
    }
    for (path, prerequisite) in prerequisites {
        if let Some(file) = files.get_mut(&path) {
            file.sql_source_prerequisites.merge(prerequisite);
        }
    }
    for (path, profile, span, call, lines) in completed {
        if let Some(file) = files.get_mut(&path) {
            file.postgres_mut().embedded_sql[profile]
                .1
                .apply_imported_sql(span, call, lines);
        }
    }
    for ((path, profile), invalidated) in invalidations {
        let embedded = &mut files.get_mut(&path).unwrap().postgres_mut().embedded_sql[profile].1;
        for call in &mut embedded.calls {
            if call
                .transaction_id
                .and_then(|id| invalidated.get(&id))
                .is_some_and(|end| *end < call.execution_range.1)
            {
                call.forget_transaction();
            }
        }
    }
    inventory_helpers::project(files, resolve);
}

fn complete(
    files: &FileIdMap<CheckFileFacts>,
    resolve: impl FnMut(&str, &Path) -> Option<PathBuf>,
) -> CompletedBatch {
    let mut shared = Shared::new(files, Locator::new(files, resolve));
    constants::collect_poisoned_records(&mut shared);
    let mut completed = Vec::new();
    let mut prerequisites = Vec::new();
    let mut locks = Vec::new();
    let mut definitions = lock_helpers::Definitions::default();
    let mut invalidations = lock_helpers::Invalidations::default();
    for (path, file) in files {
        let mut provenance = SqlSourcePrerequisites::default();
        for (profile, (options, embedded)) in file.postgres().embedded_sql.iter().enumerate() {
            for invocations in embedded
                .imported_lock_helpers
                .chunk_by(|a, b| a.span == b.span)
            {
                let completion = lock_helpers::complete(
                    &mut shared,
                    path,
                    options,
                    invocations,
                    &mut definitions,
                );
                for invocation in invocations {
                    lock_helpers::record_invalidation(
                        &mut invalidations,
                        path,
                        profile,
                        invocation,
                        completion.invalidates(invocation),
                    );
                }
                locks.push((path.clone(), profile, invocations[0].span, completion.calls));
            }
            for pending in &embedded.pending_imported {
                shared.failures.clear();
                let call = complete_call(&mut shared, path, profile, options, pending);
                provenance.record(
                    &SqlSourceKey::profile(SqlProjection::Embedded, options),
                    pending.span,
                    std::mem::take(&mut shared.failures),
                );
                if let Some((call, lines)) = call {
                    completed.push((path.clone(), profile, pending.span, call, lines));
                }
            }
        }
        if !provenance.is_empty() {
            prerequisites.push((path.clone(), provenance));
        }
    }
    (completed, prerequisites, locks, definitions, invalidations)
}

fn complete_call(
    shared: &mut Shared<'_, impl FnMut(&str, &Path) -> Option<PathBuf>>,
    path: &Path,
    profile: usize,
    options: &EmbeddedSqlOptions,
    pending: &PendingImportedSql,
) -> Option<(EmbeddedSqlCall, Vec<u32>)> {
    let mut holes = FxHashMap::default();
    let mut lines = Vec::new();
    for (index, site) in &pending.sites {
        let filled = shared.fill(profile, options, path, site)?;
        if filled.contributes_sql {
            lines.push(site.line);
        }
        holes.insert(*index, filled.texts);
    }
    let budget = if pending
        .sites
        .iter()
        .all(|(_, site)| site.member.is_some() && site.constant.is_none())
    {
        MAX_FROZEN_OBJECT_SQL_VARIANTS
    } else {
        MAX_EMBEDDED_SQL_VARIANTS
    };
    let call =
        splice_imported_sql_grouped(&pending.template, &holes, &pending.correlation, budget)?;
    Some((call, lines))
}
