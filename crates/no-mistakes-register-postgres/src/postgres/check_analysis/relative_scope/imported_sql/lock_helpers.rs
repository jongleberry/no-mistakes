use super::program::Shared;
use crate::postgres::embedded::walk::lock_helpers::{Invocation, Parameter};
use crate::postgres::{EmbeddedSqlCall, EmbeddedSqlKind, EmbeddedSqlOptions};
use crate::CheckFileFactsPostgresExt as _;
use no_mistakes_core::fx::FxHashSet;
use std::path::{Path, PathBuf};
pub(super) type Definitions =
    no_mistakes_core::fx::FxHashMap<(PathBuf, usize), no_mistakes_core::fx::FxHashSet<(u32, u32)>>;
pub(super) type Invalidations =
    no_mistakes_core::fx::FxHashMap<(PathBuf, usize), no_mistakes_core::fx::FxHashMap<u32, u32>>;

#[derive(Default)]
pub(super) struct Completion {
    pub(super) calls: Vec<EmbeddedSqlCall>,
    ended_transactions: FxHashSet<u32>,
    opaque: bool,
}

impl Completion {
    fn opaque(invocations: &[Invocation]) -> Self {
        Self {
            calls: invocations.iter().map(|item| item.call.clone()).collect(),
            opaque: true,
            ..Self::default()
        }
    }

    pub(super) fn invalidates(&self, invocation: &Invocation) -> bool {
        self.opaque
            || invocation
                .call
                .transaction_id
                .is_some_and(|id| self.ended_transactions.contains(&id))
    }
}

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
    invocations: &[Invocation],
    definitions: &mut Definitions,
) -> Completion {
    let invocation = &invocations[0];
    if !invocation.resolve_helper {
        return Completion::opaque(invocations);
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
                        .find(|(_, (profile, _))| profile.as_ref() == options)
                })
                .and_then(|(profile, (_, embedded))| {
                    embedded
                        .lock_helper_summaries
                        .get(&name)
                        .map(|summary| (path, profile, summary))
                })
        });
    let Some((origin, profile, summary)) = summary else {
        return Completion::opaque(invocations);
    };
    if summary.calls.iter().any(|query| {
        !query
            .access
            .accepts(invocation.accesses.get(query.executor).copied().flatten())
    }) {
        return Completion::opaque(invocations);
    }
    let mut completion = Completion::default();
    for query in &summary.calls {
        let Some(invocation) = invocations
            .iter()
            .find(|item| item.executor == query.executor)
        else {
            continue;
        };
        let mut call = invocation.call.clone();
        if let Some(id) = call.transaction_id {
            if completion.ended_transactions.contains(&id) {
                call.forget_transaction();
            } else if query.ends_transaction {
                completion.ended_transactions.insert(id);
            }
        }
        call.execution_awaited = true;
        call.sql_text = Some(query.sql.clone());
        call.kind = EmbeddedSqlKind::Inline;
        call.lock_helper = Some(Box::new((invocation.name.clone(), query.line)));
        call.bound_parameters = query
            .parameters
            .iter()
            .map(|parameter| match parameter {
                Parameter::Argument(index) => invocation.arguments.get(*index).cloned().flatten(),
                Parameter::Literal(value) => Some(value.clone()),
                Parameter::Unknown => None,
            })
            .collect();
        definitions
            .entry((origin.clone(), profile))
            .or_default()
            .insert(query.span);
        completion.calls.push(call);
    }
    completion
}
