use super::super::{LockHelperNames, Occurrence};
use crate::statements::{SqlFactSite, SqlStatementFileFacts};
use no_mistakes_postgres_sql::statement_facts::SqlFactPosition;
use no_mistakes_postgres_sql::SqlFunctionCallFact;

/// The SQL line and column of the function call at `index`, and where it is
/// written when that is another file.
pub fn helper_site(
    statement: &SqlStatementFileFacts,
    index: usize,
) -> (usize, usize, Option<&SqlFactPosition>) {
    let function = &statement.function_calls[index];
    let origin = statement
        .variant_locations
        .as_ref()
        .and_then(|locations| locations.position(SqlFactSite::Function(index)));
    let (line, column) = origin.map_or(
        (
            function.line.saturating_sub(statement.origin_line) + 1,
            function.column,
        ),
        |position| (position.sql_line, position.sql_column),
    );
    (
        line,
        column,
        origin.filter(|position| position.source_path.is_some()),
    )
}

pub fn sql_helper(call: &SqlFunctionCallFact, helpers: &LockHelperNames) -> Option<Occurrence> {
    let name = call.name_parts.join(".");
    helpers
        .matches_sql(&name, call.name_parts.last()?)
        .then(|| Occurrence {
            line: call.line,
            inserted_row: 0,
            column: call.column,
            category: "helper".into(),
            fingerprint: format!("sql:{:?}", call.name_parts),
            legacy_fingerprint: None,
            routine_reason: None,
        })
}
