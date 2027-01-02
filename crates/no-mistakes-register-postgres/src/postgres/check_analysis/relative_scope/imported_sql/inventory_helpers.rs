use super::locate::Locator;
use super::program::Shared;
use crate::postgres::embedded::walk::inventory_helpers::{
    GapPath, HelperCallee, InventoryHelperCall, InventoryHelperInvocation,
};
use crate::postgres::{EmbeddedSqlCall, EmbeddedSqlFileFacts, EmbeddedSqlOptions};
use crate::CheckFileFactsPostgresExt as _;
use no_mistakes_core::codebase::check_facts::CheckFileFacts;
use no_mistakes_core::codebase::ts_source::FileIdMap;
use no_mistakes_core::fx::FxHashSet;
use std::path::{Path, PathBuf};

mod deferred;
mod imports;
mod resolve;

struct Batch {
    path: PathBuf,
    profile: usize,
    span: (u32, u32),
    line: u32,
    callee: String,
    calls: Vec<InventoryHelperCall>,
    gaps: Vec<GapPath>,
    unread: Vec<GapPath>,
    result_type: Option<(u32, u32)>,
    covered: bool,
    receiver_escaped: bool,
}

pub(super) fn project(
    files: &mut FileIdMap<CheckFileFacts>,
    resolve: impl FnMut(&str, &Path) -> Option<PathBuf>,
) {
    let (batches, mut clean_spans) = {
        let bindings = super::locate::BindingFiles(files);
        let mut shared = Shared::new(files, Locator::new(&bindings, resolve));
        (collect_batches(&mut shared), deferred::guards(&mut shared))
    };
    for batch in batches {
        if !batch.receiver_escaped {
            clean_spans
                .entry((batch.path.clone(), batch.profile))
                .or_default()
                .insert(batch.span);
        }
        let embedded = files
            .get_mut(&batch.path)
            .unwrap()
            .postgres_mut()
            .embedded_mut(batch.profile);
        if batch.covered {
            let helpers = &mut embedded.inventory_helpers;
            helpers.covered_spans.insert(batch.span);
            helpers.call_lines.insert(batch.span, batch.line);
            if !batch.callee.is_empty() {
                helpers.call_names.insert(batch.span, batch.callee);
            }
            if let Some(range) = batch.result_type {
                helpers.result_types.insert(batch.span, range);
            }
            helpers.gap_paths.extend(batch.gaps);
            helpers.unread_paths.extend(batch.unread);
            embedded.inventory_helper_calls.extend(batch.calls);
        }
        embedded.inventory_helper_invocations.clear();
    }
    deferred::apply(files, &clean_spans);
}

fn collect_batches(
    shared: &mut Shared<'_, impl FnMut(&str, &Path) -> Option<PathBuf>>,
) -> Vec<Batch> {
    let mut batches = Vec::new();
    for (path, file) in shared.files {
        for (profile, (options, embedded)) in file.postgres().embedded_sql.iter().enumerate() {
            if embedded.inventory_helper_invocations.is_empty() {
                continue;
            }
            for chunk in embedded
                .inventory_helper_invocations
                .chunk_by(|a, b| a.span == b.span)
            {
                let span = chunk[0].span;
                let proven = recorded_call(embedded, span)
                    .is_some_and(|call| !call.is_unanalyzable())
                    || embedded.calls.iter().any(|call| {
                        call.lock_helper_origin
                            && call.execution_range == span
                            && !call.is_unanalyzable()
                    });
                let is_library = |item: &InventoryHelperInvocation| {
                    item.callee
                        .as_ref()
                        .is_some_and(|c| c.library(&embedded.inventory_helpers.library))
                };
                let library = chunk.iter().any(is_library);
                let non_library: Vec<_> =
                    chunk.iter().filter(|i| !is_library(i)).cloned().collect();
                let mut gaps = Vec::new();
                let mut unread = Vec::new();
                let mut receiver_escaped = false;
                // A library function is not read, so SQL passed to it stays unread.
                if library
                    && !proven
                    && chunk
                        .iter()
                        .any(|item| imports::can_be_sql(shared, path, options, &item.sql))
                {
                    unread.push(vec![(path.clone(), span)]);
                }
                batches.push(Batch {
                    path: path.clone(),
                    profile,
                    span,
                    line: chunk[0].call.line,
                    callee: chunk[0].call.callee.clone(),
                    calls: if proven || non_library.is_empty() {
                        Vec::new()
                    } else {
                        let args = (&mut gaps, &mut unread, &mut receiver_escaped);
                        resolve_chunk(shared, path, options, &non_library, args)
                    },
                    gaps,
                    unread,
                    result_type: chunk[0].call.result_type_range,
                    covered: !proven,
                    receiver_escaped,
                });
            }
        }
    }
    batches
}

fn is_statement(item: &InventoryHelperInvocation) -> bool {
    matches!(item.callee, Some(HelperCallee::Statement(_)))
}

fn embedded_sql<'a>(
    shared: &Shared<'a, impl FnMut(&str, &Path) -> Option<PathBuf>>,
    path: &Path,
    options: &EmbeddedSqlOptions,
) -> Option<&'a EmbeddedSqlFileFacts> {
    let mut profiles = shared.files.get(path)?.postgres().embedded_sql.iter();
    let (_, embedded) = profiles.find(|(profile, _)| profile.as_ref() == options)?;
    Some(embedded)
}

// Receiver spelling does not establish an executor. Use the prepared call
// at the exact source span, both at transaction sites and inside helpers.
fn recorded_call(embedded: &EmbeddedSqlFileFacts, span: (u32, u32)) -> Option<&EmbeddedSqlCall> {
    let index = embedded.call_spans.iter().position(|s| *s == span)?;
    embedded.calls.get(index)
}

fn resolve_chunk(
    shared: &mut Shared<'_, impl FnMut(&str, &Path) -> Option<PathBuf>>,
    path: &Path,
    options: &EmbeddedSqlOptions,
    chunk: &[InventoryHelperInvocation],
    (gaps, unread, receiver_escaped): (&mut Vec<GapPath>, &mut Vec<GapPath>, &mut bool),
) -> Vec<InventoryHelperCall> {
    if chunk.iter().any(|item| item.call.callback_transport) {
        return Vec::new();
    }
    let statement = chunk.iter().any(is_statement);
    let template = &chunk[0].call;
    let mut out = Vec::new();
    let mut seen_sql: FxHashSet<(PathBuf, (u32, u32))> = FxHashSet::default();
    // Beside its declared SQL, a library call hands the transaction to nobody else.
    for item in chunk.iter().filter(|item| !statement || is_statement(item)) {
        let mut route = vec![(path.to_owned(), item.gap.unwrap_or(item.span))];
        let (Some(callee), Some(slot)) = (&item.callee, &item.slot) else {
            *receiver_escaped = true;
            gaps.push(route);
            continue;
        };
        let mut visited = FxHashSet::default();
        let mut ctx = resolve::ResolveCtx {
            options,
            template,
            visited: &mut visited,
            seen_sql: &mut seen_sql,
            out: &mut out,
            gaps,
            unread,
            route: &mut route,
            receiver_escaped,
        };
        resolve::walk_helper(shared, path, callee, slot, 0, &mut ctx);
    }
    out
}
