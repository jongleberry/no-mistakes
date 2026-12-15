use super::findings::matches_sql_helper;
use super::Policy;
use no_mistakes_postgres_engine::statements::SqlFactSite;
use no_mistakes_postgres_engine::SqlStatementFileFacts;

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
