//! The sites of each reading of one query, and their merge.

use super::{reasons_in_sql::SqlReasons, Positions};
use crate::embedded::EmbeddedSqlCall;
use crate::lock_inventory::reasons::Reason;
use crate::lock_inventory::{helper_site, places, sql_helper, LockHelperNames, Occurrence};
use crate::statements::SqlStatementFileFacts;
use std::collections::BTreeMap;
use std::path::PathBuf;

/// The file and line a site is written on, when not where the query runs, and
/// the site without its reason.
type SiteKey = (Option<PathBuf>, Option<usize>, Occurrence);

/// What a reading says of a site without that making it another site: readings
/// of one query can differ in their comments, and in how many lines of inserted
/// text stand above one lock.
#[derive(Default)]
pub(super) struct Seen {
    count: usize,
    reason: Option<Option<Reason>>,
    /// Whether the site is in inserted text (for a hole, usually lines after
    /// the first), where findings need its place to stay apart.
    later_line: bool,
}

pub(super) type Sites = BTreeMap<SiteKey, Seen>;

fn add(sites: &mut Sites, key: SiteKey, seen: Seen) {
    let previous = sites.entry(key).or_default();
    previous.count = previous.count.max(seen.count);
    previous.reason = previous.reason.take().or(seen.reason);
    previous.later_line |= seen.later_line;
}

/// Adds one reading: a site occurs as often as in the reading that has most of
/// it, with the reason of the first reading that sees one.
pub(super) fn merge(sites: &mut Sites, version: Sites) {
    for (key, seen) in version {
        add(sites, key, seen);
    }
}

pub(super) fn append_to(sites: Sites, out: &mut Vec<Occurrence>) {
    for ((_, _, mut site), seen) in sites {
        site.routine_reason = seen.reason;
        if !seen.later_line {
            site.inserted_row = 0;
        }
        out.extend(std::iter::repeat_n(site, seen.count));
    }
}

/// One more of a site within a reading.
fn count(sites: &mut Sites, key: SiteKey, reason: Option<Option<Reason>>, later_line: bool) {
    let count = sites.get(&key).map_or(0, |seen| seen.count) + 1;
    let seen = Seen {
        count,
        reason,
        later_line,
    };
    add(sites, key, seen);
}

pub(super) fn version_sites(
    helpers: &LockHelperNames,
    call: &EmbeddedSqlCall,
    statement: &SqlStatementFileFacts,
    positions: Option<&Positions<'_>>,
    in_sql: Option<&SqlReasons>,
) -> Sites {
    let mut sites = Sites::new();
    if let Some(positions) = positions {
        add_locks(&mut sites, statement, positions, in_sql);
        add_helpers(&mut sites, helpers, call, statement, positions, in_sql);
    }
    sites
}

fn add_locks(
    sites: &mut Sites,
    statement: &SqlStatementFileFacts,
    positions: &Positions<'_>,
    in_sql: Option<&SqlReasons>,
) {
    let locks: Vec<_> = statement
        .lock_inventory
        .iter()
        .map(|lock| {
            let (file, line, column) = positions.source(lock.line, lock.column);
            let offset = positions.origin(lock.line, lock.column).2;
            let later_line = positions.inserted_row(lock.line, lock.column) != 0;
            (lock, file, line, column, offset, later_line)
        })
        .collect();
    let alike: Vec<_> = locks
        .iter()
        .map(|(lock, file, line, _, offset, _)| {
            (
                (file, *line, &lock.category, *offset),
                positions.numbers_places(),
            )
        })
        .collect();
    let places = places(&alike);
    for ((lock, source_file, line, column, _, later_line), place) in locks.into_iter().zip(places) {
        let site = Occurrence {
            line,
            inserted_row: place,
            column,
            category: lock.category.clone(),
            fingerprint: lock.fingerprint.clone(),
            legacy_fingerprint: lock.legacy_fingerprint.clone(),
            routine_reason: None,
        };
        let reason = in_sql.and_then(|reasons| reasons.above(lock.line));
        count(sites, (source_file, None, site), reason, later_line);
    }
}

/// Helper calls are given places and reasons as locks are. A call written in
/// this file keeps its SQL column, not the offset of its text, so behind an
/// optional part it counts once per column. Saved baselines hold that number.
/// A call from an imported constant has the source offset of its text there,
/// or 0 and its source line when the offset is not known.
fn add_helpers(
    sites: &mut Sites,
    helpers: &LockHelperNames,
    call: &EmbeddedSqlCall,
    statement: &SqlStatementFileFacts,
    positions: &Positions<'_>,
    in_sql: Option<&SqlReasons>,
) {
    let mut found = Vec::new();
    for (index, function) in statement.function_calls.iter().enumerate() {
        let Some(mut helper) = sql_helper(function, helpers) else {
            continue;
        };
        let (sql_line, sql_column, imported) = helper_site(statement, index);
        let source_line = imported.and_then(|position| {
            helper.line = call.line as usize;
            helper.column = position.source_offset.unwrap_or(0);
            (helper.column == 0).then_some(position.source_line)
        });
        let source_file = imported.and_then(|position| position.source_path.clone());
        let later_line = positions.inserted_row(sql_line, sql_column) != 0;
        found.push((source_file, source_line, helper, sql_line, later_line));
    }
    let alike: Vec<_> = found
        .iter()
        .map(|(file, source_line, helper, _, _)| {
            (
                (file, *source_line, helper.line, helper.column),
                positions.numbers_places(),
            )
        })
        .collect();
    let places = places(&alike);
    for ((source_file, source_line, mut helper, sql_line, later_line), place) in
        found.into_iter().zip(places)
    {
        helper.inserted_row = place;
        let reason = in_sql.and_then(|reasons| reasons.above(sql_line));
        count(
            sites,
            (source_file, source_line, helper),
            reason,
            later_line,
        );
    }
}
