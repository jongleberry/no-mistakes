use super::super::literal_sql::LiteralSql;
use no_mistakes_postgres_sql::npgsql_parameters::npgsql_positional_parameters;

/// The command text as Npgsql sends it. This runs on the finished text of an
/// executed command, so a literal is never read apart from the rest of its
/// statement. Source positions move only where `$n` is longer than its name.
pub(super) fn positional(mut sql: LiteralSql) -> LiteralSql {
    let Some(rewritten) = npgsql_positional_parameters(&sql.text) else {
        return sql;
    };
    for position in &mut sql.positions {
        let shift: u32 = rewritten
            .widened
            .iter()
            .filter(|wide| {
                wide.line == u64::from(position.sql_line)
                    && wide.column < u64::from(position.sql_column)
            })
            .map(|wide| wide.added)
            .sum();
        position.sql_column += shift;
    }
    sql.text = rewritten.sql;
    sql
}

#[cfg(test)]
mod tests;
