use super::{origins, VariantContext};
use crate::lock_reason::findings::{is_lock_category, FileOutcome, SiteIdentity};
use no_mistakes_postgres_engine::lock_inventory::{places, Positions};
use no_mistakes_postgres_engine::SqlStatementFileFacts;

pub(super) fn check_embedded_locks(
    check: &VariantContext<'_>,
    statement: &SqlStatementFileFacts,
    positions: &Positions<'_>,
    fragments: &crate::lock_reason::FragmentReasons,
    out: &mut FileOutcome,
) {
    let locks: Vec<_> = statement
        .lock_inventory
        .iter()
        .filter(|lock| is_lock_category(&lock.category))
        .map(|lock| {
            let mut origin = positions.origin(lock.line, lock.column);
            origin.2 = origin
                .2
                .or_else(|| check.variant_offset(positions, lock.line, lock.column));
            let report_line = if origin.0.is_some() || check.helper_application {
                check.call_line
            } else {
                origin.1
            };
            (lock, origin, report_line)
        })
        .collect();
    let alike: Vec<_> = locks
        .iter()
        .map(|(lock, origin, report_line)| {
            let key = (*report_line, &lock.category, origin.2);
            (key, positions.numbers_places())
        })
        .collect();
    for ((lock, origin, report_line), place) in locks.into_iter().zip(places(&alike)) {
        let (source_file, origin_line, offset, fragment_column) = origin;
        let base = check
            .sql_comments
            .status_for_sql_statement(
                lock.statement_start_line,
                lock.statement_start_column,
                lock.statement_end_line,
            )
            .merge(check.call_status);
        // Where the SQL starts and where the lock is: an appended lock can be
        // in another statement, or follow SQL from another file.
        let sites = [
            (lock.statement_start_line, lock.statement_start_column),
            (lock.line, lock.column),
        ];
        let mut status = origins::merge_site_reasons(base, positions, sites, check);
        if let (Some(path), Some(at)) = (&source_file, offset) {
            status = status.merge(fragments.at(path, at));
        }
        let identity_column = if source_file.is_some() {
            fragment_column
        } else {
            lock.column
        };
        let isolation = lock.isolation_at(&statement.lock_isolation, check.isolation);
        let in_inserted = positions.inserted_row(lock.line, lock.column) != 0;
        out.push_reason(
            check.rel,
            (
                report_line,
                SiteIdentity::mapped(
                    source_file,
                    origin_line,
                    identity_column,
                    offset,
                    check.call_start,
                )
                .placed(place, in_inserted, (lock.line, lock.column)),
            ),
            &lock.category,
            status,
            check.marker,
            isolation,
        );
    }
}
