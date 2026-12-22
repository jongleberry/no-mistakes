use super::locate::Locator;
use super::program::Shared;
use crate::codebase::check_facts::CheckFileFacts;
use crate::codebase::postgres::embedded::walk::inventory_helpers::{
    InventoryHelperCall, InventoryHelperInvocation,
};
use crate::codebase::postgres::{
    EmbeddedSqlCall, EmbeddedSqlFileFacts, EmbeddedSqlKind, EmbeddedSqlOptions,
};
use crate::codebase::ts_source::FileIdMap;
use crate::fx::FxHashSet;
use std::path::{Path, PathBuf};

mod resolve;

struct Batch {
    path: PathBuf,
    profile: usize,
    span: (u32, u32),
    calls: Vec<InventoryHelperCall>,
    covered: bool,
}

pub(super) fn project(
    files: &mut FileIdMap<CheckFileFacts>,
    resolve: impl FnMut(&str, &Path) -> Option<PathBuf>,
) {
    let batches = {
        let mut shared = Shared::new(files, Locator::new(files, resolve));
        collect_batches(&mut shared)
    };
    for batch in batches {
        let embedded = &mut files
            .get_mut(&batch.path)
            .unwrap()
            .postgres_mut()
            .embedded_sql[batch.profile]
            .1;
        if batch.covered {
            embedded.inventory_helpers.covered_spans.insert(batch.span);
            embedded.inventory_helper_calls.extend(batch.calls);
        }
        embedded.inventory_helper_invocations.clear();
    }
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
                batches.push(Batch {
                    path: path.clone(),
                    profile,
                    span,
                    calls: if proven {
                        Vec::new()
                    } else {
                        resolve_chunk(shared, path, options, chunk)
                    },
                    covered: !proven,
                });
            }
        }
    }
    batches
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
) -> Vec<InventoryHelperCall> {
    if chunk.iter().any(|item| item.call.callback_transport) {
        return Vec::new();
    }
    let template = &chunk[0].call;
    let mut out = Vec::new();
    let mut unresolved = false;
    let mut seen_sql: FxHashSet<(PathBuf, (u32, u32))> = FxHashSet::default();
    for item in chunk {
        let (Some(callee), Some(slot)) = (&item.callee, &item.slot) else {
            unresolved = true;
            continue;
        };
        let mut visited = FxHashSet::default();
        let mut ctx = resolve::ResolveCtx {
            options,
            template,
            visited: &mut visited,
            seen_sql: &mut seen_sql,
            out: &mut out,
            unresolved: &mut unresolved,
        };
        resolve::walk_helper(shared, path, callee, slot, 0, &mut ctx);
    }
    if unresolved {
        out.push(InventoryHelperCall {
            call: template.clone(),
            origin_file: None,
        });
    }
    out
}

pub(super) fn anchor_call(source: &EmbeddedSqlCall, template: &EmbeddedSqlCall) -> EmbeddedSqlCall {
    let mut call = template.clone();
    call.sql_text = source.sql_text.clone();
    call.kind = if source.variants.is_empty() && !source.is_unanalyzable() {
        EmbeddedSqlKind::Inline
    } else {
        source.kind
    };
    call.variants = source
        .variants
        .iter()
        .map(|variant| {
            let mut cloned = variant.clone();
            cloned.line = template.line;
            cloned.sql_source_positions.clear();
            cloned.sql_source_offsets = Default::default();
            cloned
        })
        .collect();
    call.declaration_line = None;
    call.sql_source_positions.clear();
    call.sql_source_offsets = Default::default();
    call
}
