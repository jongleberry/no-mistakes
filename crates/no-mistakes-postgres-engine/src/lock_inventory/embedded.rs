use super::{normalize_whitespace, FileInventory, Gap, LockHelperNames};
use crate::embedded::{EmbeddedSqlCall, EmbeddedSqlKind};
use crate::fx::FxHashSet;
use crate::statements::SqlStatementFileFacts;
use std::collections::BTreeMap;

mod gaps;
mod positions;
mod reasons_in_sql;
mod sites;
pub use positions::Positions;

/// Whether `call` only hands its executor to a helper that was followed. True
/// means only that the call has no SQL of its own to record here; each rule
/// decides whether the call still gets an advisory for the helper's SQL.
pub fn hands_off_to_followed_helper(
    call: &EmbeddedSqlCall,
    covered_helper_spans: Option<&FxHashSet<(u32, u32)>>,
) -> bool {
    call.callback_transport
        // A forwarded dynamic query can also appear as a provisional executor call.
        || ((call.lock_helper_origin || call.is_unanalyzable())
            && covered_helper_spans.is_some_and(|spans| spans.contains(&call.execution_range)))
}

pub fn record_embedded_calls(
    row: &mut FileInventory,
    calls: &[EmbeddedSqlCall],
    mut statements: &[SqlStatementFileFacts],
    helpers: &LockHelperNames,
    reason: Option<(&str, usize)>,
    source: Option<&str>,
    covered_helper_spans: Option<&FxHashSet<(u32, u32)>>,
) {
    for call in calls {
        let version_count = if call.variants.is_empty() {
            usize::from(call.sql_text.is_some())
        } else {
            call.variants.len()
        };
        // Preparation emits one row per SQL-bearing version in call order.
        let (versions, remaining) = statements.split_at(version_count);
        statements = remaining;
        if hands_off_to_followed_helper(call, covered_helper_spans) {
            continue;
        }
        let gap_fingerprint = embedded_gap_fingerprint(call, source, row);
        if call.variants.is_empty()
            && (versions.is_empty() || call.kind == EmbeddedSqlKind::Dynamic)
        {
            row.gaps.push(Gap {
                query: Some((
                    call.execution_range,
                    if call.forms_limit_exceeded {
                        crate::SqlResidualReason::SqlVariantsTruncated
                    } else {
                        crate::SqlResidualReason::OpaqueSqlTail
                    },
                )),
                line: call.line as usize,
                reason: if call.forms_limit_exceeded {
                    "executor SQL alternatives exceed the analysis limit"
                } else {
                    "executor SQL could not be resolved"
                },
                fingerprint: gap_fingerprint,
            });
            continue;
        }
        let mut sites = BTreeMap::new();
        let mut gaps = gaps::AlternativeGaps::default();
        let inserted = reasons_in_sql::has_inserted_text(call);
        for (variant_index, statement) in versions.iter().enumerate() {
            if !gaps.record(
                call,
                variant_index,
                statement,
                &gap_fingerprint,
                &mut row.parse_failure_lines,
            ) {
                let has_sites =
                    !statement.lock_inventory.is_empty() || !statement.function_calls.is_empty();
                let positions =
                    (has_sites || reason.is_some()).then(|| Positions::new(call, variant_index));
                // Inserted text shares one source line, so there a window of
                // source lines says nothing: count the lines of the SQL.
                let in_sql = match (reason, positions.as_ref()) {
                    (Some((marker, window)), Some(positions)) if inserted => {
                        Some(reasons_in_sql::SqlReasons::new(positions, marker, window))
                    }
                    (Some((marker, _)), Some(positions)) => {
                        reasons_in_sql::record(row, positions, marker);
                        None
                    }
                    _ => None,
                };
                let version = sites::version_sites(
                    helpers,
                    call,
                    statement,
                    positions.as_ref(),
                    in_sql.as_ref(),
                );
                sites::merge(&mut sites, version);
            }
        }
        gaps.append_to(&mut row.gaps);
        sites::append_to(sites, &mut row.sites);
    }
    debug_assert!(statements.is_empty());
}

fn embedded_gap_fingerprint(
    call: &EmbeddedSqlCall,
    source: Option<&str>,
    row: &mut FileInventory,
) -> String {
    let (start, end) = (
        call.execution_range.0 as usize,
        call.execution_range.1 as usize,
    );
    if let Some(snippet) = source
        .and_then(|src| src.get(start..end))
        .filter(|snippet| !snippet.is_empty())
    {
        if let Some((left, right)) = call.result_type_range {
            let mut runtime = snippet.to_owned();
            runtime.replace_range(left as usize - start..right as usize - start, "");
            let original = format!("ts:{}", normalize_whitespace(snippet));
            row.runtime_calls.insert(
                original.clone(),
                format!("ts:{}", normalize_whitespace(&runtime)),
            );
            return original;
        }
        return format!("ts:{}", normalize_whitespace(snippet));
    }
    match call.sql_text.as_deref() {
        Some(sql) => format!("ts:{}:{}", call.callee, normalize_whitespace(sql)),
        None => format!("ts:{}", call.callee),
    }
}
