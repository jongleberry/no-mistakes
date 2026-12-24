use super::super::{LockHelperNames, Occurrence};
use no_mistakes_postgres_sql::SqlFunctionCallFact;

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
