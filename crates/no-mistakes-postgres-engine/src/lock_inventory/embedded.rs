use super::{normalize_whitespace, sql_helper, FileInventory, Gap, LockHelperNames, Occurrence};
use crate::embedded::{EmbeddedSqlCall, EmbeddedSqlKind};
use crate::fx::FxHashSet;
use crate::statements::{SqlFactSite, SqlStatementFileFacts};
use std::collections::BTreeMap;
use std::path::PathBuf;

mod gaps;
mod positions;
pub use positions::Positions;

type VersionSites = BTreeMap<(Option<PathBuf>, Option<usize>, Occurrence), usize>;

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
    reason_marker: Option<&str>,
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
                line: call.line as usize,
                reason: "executor SQL could not be resolved",
                fingerprint: gap_fingerprint,
            });
            continue;
        }
        let mut sites = BTreeMap::new();
        let mut gaps = gaps::AlternativeGaps::default();
        for (variant_index, statement) in versions.iter().enumerate() {
            if !gaps.record(
                call,
                variant_index,
                statement,
                &gap_fingerprint,
                &mut row.parse_failure_lines,
            ) {
                let positions = (!statement.lock_inventory.is_empty() || reason_marker.is_some())
                    .then(|| Positions::new(call, variant_index));
                for (site, count) in version_sites(helpers, call, statement, positions.as_ref()) {
                    let previous = sites.entry(site).or_insert(0);
                    *previous = (*previous).max(count);
                }
                if let (Some(marker), Some(positions)) = (reason_marker, positions.as_ref()) {
                    for (line, column, reason) in
                        super::reasons::sql_markers(positions.sql(), marker)
                    {
                        let (source_file, source_line, _, _) = positions.origin(line, column);
                        if source_file.is_none() {
                            let inserted = positions.inserted_row(line, column);
                            row.reason_lines.insert((source_line, inserted), reason);
                        }
                    }
                }
            }
        }
        gaps.append_to(&mut row.gaps);
        for ((_, _, site), count) in sites {
            row.sites.extend(std::iter::repeat_n(site, count));
        }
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

fn version_sites(
    helpers: &LockHelperNames,
    call: &EmbeddedSqlCall,
    statement: &SqlStatementFileFacts,
    positions: Option<&Positions<'_>>,
) -> VersionSites {
    let mut sites = BTreeMap::new();
    if let Some(positions) = positions {
        for lock in &statement.lock_inventory {
            let (source_file, line, column) = positions.source(lock.line, lock.column);
            let site = Occurrence {
                line,
                inserted_row: positions.inserted_row(lock.line, lock.column),
                column,
                category: lock.category.clone(),
                fingerprint: lock.fingerprint.clone(),
                legacy_fingerprint: lock.legacy_fingerprint.clone(),
                routine_reason: None,
            };
            *sites.entry((source_file, None, site)).or_insert(0) += 1;
        }
    }
    for (index, function) in statement.function_calls.iter().enumerate() {
        let Some(mut helper) = sql_helper(function, helpers) else {
            continue;
        };
        let imported = statement
            .variant_locations
            .as_ref()
            .and_then(|locations| locations.position(SqlFactSite::Function(index)))
            .filter(|position| position.source_path.is_some());
        let source_line = imported.and_then(|position| {
            helper.line = call.line as usize;
            helper.column = position.source_offset.unwrap_or(0);
            (helper.column == 0).then_some(position.source_line)
        });
        let source_file = imported.and_then(|position| position.source_path.clone());
        *sites.entry((source_file, source_line, helper)).or_insert(0) += 1;
    }
    sites
}
