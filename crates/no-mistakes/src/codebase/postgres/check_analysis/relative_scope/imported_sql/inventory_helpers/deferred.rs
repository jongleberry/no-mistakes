use crate::codebase::check_facts::CheckFileFacts;
use crate::codebase::postgres::embedded::walk::inventory_helpers::downgrade_call_to_dynamic;
use crate::codebase::postgres::{EmbeddedSqlCall, EmbeddedSqlKind};
use crate::codebase::ts_source::FileIdMap;
use crate::fx::{FxHashMap, FxHashSet};
use std::path::PathBuf;

pub(super) fn apply(
    files: &mut FileIdMap<CheckFileFacts>,
    clean_spans: &FxHashMap<(PathBuf, usize), FxHashSet<(u32, u32)>>,
) {
    for (path, file) in files {
        for (profile, (_, embedded)) in file.postgres_mut().embedded_sql.iter_mut().enumerate() {
            let deferred = std::mem::take(&mut embedded.inventory_helpers.deferred_member_calls);
            if deferred.is_empty() {
                continue;
            }
            let clean = clean_spans.get(&(path.clone(), profile));
            let downgrade: FxHashSet<(u32, u32)> = deferred
                .into_iter()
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
