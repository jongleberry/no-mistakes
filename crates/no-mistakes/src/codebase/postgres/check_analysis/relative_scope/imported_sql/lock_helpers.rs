use super::program::Shared;
use crate::codebase::postgres::embedded::walk::lock_helpers::{Invocation, Parameter};
use crate::codebase::postgres::{EmbeddedSqlCall, EmbeddedSqlKind, EmbeddedSqlOptions};
use std::path::{Path, PathBuf};
pub(super) type Definitions =
    crate::fx::FxHashMap<(PathBuf, usize), crate::fx::FxHashSet<(u32, u32)>>;
pub(super) type Invalidations =
    crate::fx::FxHashMap<(PathBuf, usize), crate::fx::FxHashMap<u32, u32>>;

pub(super) fn record_invalidation(
    invalidations: &mut Invalidations,
    path: &Path,
    profile: usize,
    invocation: &Invocation,
    receiver_uncertain: bool,
) {
    let Some(transaction) = invocation.call.transaction_id else {
        return;
    };
    if invocation.deferred_receiver_escape() && receiver_uncertain {
        invalidations
            .entry((path.to_path_buf(), profile))
            .or_default()
            .entry(transaction)
            .and_modify(|end| *end = (*end).min(invocation.span.1))
            .or_insert(invocation.span.1);
    }
}

pub(super) fn complete(
    shared: &mut Shared<'_, impl FnMut(&str, &Path) -> Option<PathBuf>>,
    path: &Path,
    options: &EmbeddedSqlOptions,
    invocation: &Invocation,
    definitions: &mut Definitions,
) -> (Vec<EmbeddedSqlCall>, bool) {
    if !invocation.resolve_helper {
        return (vec![invocation.call.clone()], true);
    }
    let summary = shared
        .find(path, &invocation.name, None)
        .and_then(|(path, name)| {
            shared
                .files
                .get(&path)
                .and_then(|file| {
                    file.postgres()
                        .embedded_sql
                        .iter()
                        .enumerate()
                        .find(|(_, (profile, _))| profile == options)
                })
                .and_then(|(profile, (_, embedded))| {
                    embedded
                        .lock_helper_summaries
                        .get(&name)
                        .map(|summary| (path, profile, summary))
                })
        });
    let mut calls = Vec::new();
    let mut ends_transaction = false;
    if let Some((origin, profile, summary)) = summary {
        if summary.calls.iter().any(|query| {
            !query
                .access
                .accepts(invocation.accesses.get(query.executor).copied().flatten())
        }) {
            return (vec![invocation.call.clone()], true);
        }
        for query in summary
            .calls
            .iter()
            .filter(|query| query.executor == invocation.executor)
        {
            let mut call = invocation.call.clone();
            if ends_transaction {
                call.forget_transaction();
            }
            ends_transaction |= query.ends_transaction;
            call.execution_awaited = true;
            call.sql_text = Some(query.sql.clone());
            call.kind = EmbeddedSqlKind::Inline;
            call.lock_helper = Some(Box::new((invocation.name.clone(), query.line)));
            call.bound_parameters = query
                .parameters
                .iter()
                .map(|parameter| match parameter {
                    Parameter::Argument(index) => {
                        invocation.arguments.get(*index).cloned().flatten()
                    }
                    Parameter::Literal(value) => Some(value.clone()),
                    Parameter::Unknown => None,
                })
                .collect();
            definitions
                .entry((origin.clone(), profile))
                .or_default()
                .insert(query.span);
            calls.push(call);
        }
    } else {
        return (vec![invocation.call.clone()], true);
    }
    (calls, ends_transaction)
}
