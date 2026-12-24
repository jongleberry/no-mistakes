use super::findings::{matches_sql_helper, statement_has_lock_work};
use super::Policy;
use no_mistakes_postgres_engine::statements::SqlFactSite;
use no_mistakes_postgres_engine::SqlStatementFileFacts;

/// Whether judging this statement could report anything: a lock or a helper
/// that needs a reason, or SQL that cannot be read in full.
pub fn statement_is_judged(options: &Policy, statement: &SqlStatementFileFacts) -> bool {
    statement.parse_failed
        || statement_has_lock_work(options, statement)
        || !statement.lock_inventory_unanalyzed.is_empty()
        || unmatched_advisories(options, statement).next().is_some()
}

pub(super) fn unmatched_advisories<'a>(
    options: &'a Policy,
    statement: &'a SqlStatementFileFacts,
) -> impl Iterator<Item = (usize, usize)> + 'a {
    statement
        .lock_inventory_unmatched_advisories
        .iter()
        .copied()
        .filter(move |&pos| {
            !statement.parse_failed && !helper_covers_advisory(options, statement, pos)
        })
}

fn helper_covers_advisory(
    options: &Policy,
    statement: &SqlStatementFileFacts,
    pos: (usize, usize),
) -> bool {
    statement
        .function_calls
        .iter()
        .enumerate()
        .any(|(i, call)| {
            if !matches_sql_helper(options, call) {
                return false;
            }
            let call_pos = statement
                .variant_locations
                .as_ref()
                .and_then(|l| l.position(SqlFactSite::Function(i)))
                .map_or_else(
                    || {
                        (
                            call.line
                                .saturating_sub(statement.origin_line.saturating_sub(1)),
                            call.column,
                        )
                    },
                    |p| (p.sql_line, p.sql_column),
                );
            call_pos == pos
        })
}
