use super::resolve::ResolveCtx;
use crate::postgres::embedded::walk::inventory_helpers::{
    downgrade_call_to_dynamic, InventoryHelperCall,
};
use crate::postgres::{EmbeddedSqlCall, EmbeddedSqlFileFacts, EmbeddedSqlKind};
use crate::CheckFileFactsPostgresExt as _;
use no_mistakes_core::codebase::check_facts::CheckFileFacts;
use no_mistakes_core::codebase::ts_source::FileIdMap;
use no_mistakes_core::fx::{FxHashMap, FxHashSet};
use std::path::{Path, PathBuf};

pub(super) fn record_direct_sql(
    embedded: &EmbeddedSqlFileFacts,
    target_path: &Path,
    call_span: (u32, u32),
    ctx: &mut ResolveCtx<'_>,
) {
    if !ctx.seen_sql.insert((target_path.to_path_buf(), call_span)) {
        return;
    }
    let direct = super::recorded_call(embedded, call_span);
    let query_span = embedded
        .inventory_helpers
        .repeated
        .get(&call_span)
        .unwrap_or(&call_span);
    if let Some(call) = direct.or_else(|| embedded.inventory_helpers.queries.get(query_span)) {
        if call.is_unanalyzable() && call.variants.is_empty() {
            ctx.gaps.push(ctx.route.clone());
            return;
        }
        ctx.out.push(InventoryHelperCall {
            call: anchor_call(call, ctx.template),
            origin_file: direct.map(|_| target_path.to_path_buf()),
            sql_file: target_path.to_path_buf(),
            sql_span: *query_span,
        });
    } else {
        *ctx.receiver_escaped = true;
        ctx.gaps.push(ctx.route.clone());
    }
}

pub(super) fn apply(
    files: &mut FileIdMap<CheckFileFacts>,
    clean_spans: &FxHashMap<(PathBuf, usize), FxHashSet<(u32, u32)>>,
) {
    for (path, file) in files {
        for (profile, (_, embedded)) in file.postgres_mut().embedded_sql.iter_mut().enumerate() {
            if embedded.inventory_helpers.deferred_member_calls.is_empty() {
                continue;
            }
            let embedded = std::sync::Arc::make_mut(embedded);
            let deferred = std::mem::take(&mut embedded.inventory_helpers.deferred_member_calls);
            let clean = clean_spans.get(&(path.clone(), profile));
            // A caller with a known executor already reached this SQL. Keep the
            // direct site because inventory suppresses its duplicate at the caller.
            // Explicit writes downgrade the call before helper resolution.
            let reached: FxHashSet<_> = embedded
                .inventory_helper_calls
                .iter()
                .filter(|call| call.origin_file.as_ref() == Some(path))
                .map(|call| call.sql_span)
                .collect();
            let downgrade: FxHashSet<(u32, u32)> = deferred
                .into_iter()
                .filter(|item| !reached.contains(&item.call_span))
                .filter(|item| {
                    !item
                        .escape_calls
                        .iter()
                        .all(|span| clean.is_some_and(|set| set.contains(span)))
                })
                .map(|item| item.call_span)
                .collect();
            if downgrade.is_empty() {
                continue;
            }
            for (call, span) in embedded.calls.iter_mut().zip(&embedded.call_spans) {
                if downgrade.contains(span) {
                    downgrade_call_to_dynamic(call);
                }
            }
            for (span, call) in &mut embedded.inventory_helpers.queries {
                if downgrade.contains(span) {
                    downgrade_call_to_dynamic(call);
                }
            }
        }
    }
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

pub(super) fn guards(
    shared: &mut super::Shared<'_, impl FnMut(&str, &Path) -> Option<PathBuf>>,
) -> FxHashMap<(PathBuf, usize), FxHashSet<(u32, u32)>> {
    let mut clean = FxHashMap::default();
    for (path, file) in shared.files {
        for (profile, (options, embedded)) in file.postgres().embedded_sql.iter().enumerate() {
            let helpers = &embedded.inventory_helpers;
            let mut seen = FxHashSet::default();
            for &span in helpers
                .deferred_member_calls
                .iter()
                .flat_map(|item| &item.escape_calls)
            {
                let Some(callee) = helpers.guard_candidate(span) else {
                    continue;
                };
                if seen.insert(span)
                    && super::resolve::lookup_helper(shared, path, callee, options)
                        .is_some_and(|(_, _, helper, _)| helper.is_read_only_guard())
                {
                    clean
                        .entry((path.clone(), profile))
                        .or_insert_with(FxHashSet::default)
                        .insert(span);
                }
            }
        }
    }
    clean
}
