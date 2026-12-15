//! Project prepared test SQL into source sites without allocating another fact set.
use no_mistakes_postgres_sql::{statement_facts::SqlFactSite, SqlStatementFileFacts};

pub enum Operation<'a> {
    Statement(&'a str),
    Setting(&'a str),
    Sleep,
}

pub fn operations(
    facts: &SqlStatementFileFacts,
) -> impl Iterator<Item = (SqlFactSite, usize, Operation<'_>)> {
    let kinds = facts
        .statement_kinds
        .iter()
        .enumerate()
        .map(|(index, kind)| {
            (
                SqlFactSite::StatementKind(index),
                kind.line,
                Operation::Statement(&kind.kind),
            )
        });
    let settings = facts
        .setting_uses
        .iter()
        .enumerate()
        .map(|(index, setting)| {
            (
                SqlFactSite::Setting(index),
                setting.line,
                Operation::Setting(&setting.name),
            )
        });
    let sleeps = facts
        .function_calls
        .iter()
        .enumerate()
        .filter(|(_, call)| is_pg_sleep(&call.name_parts))
        .map(|(index, call)| (SqlFactSite::Function(index), call.line, Operation::Sleep));
    kinds.chain(settings).chain(sleeps)
}

fn is_pg_sleep(parts: &[String]) -> bool {
    matches!(parts, [name] if name == "pg_sleep")
        || matches!(parts, [schema, name] if schema == "pg_catalog" && name == "pg_sleep")
}

#[cfg(test)]
mod tests;
