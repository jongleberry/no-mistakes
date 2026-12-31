use no_mistakes_postgres_sql::parse_postgres_sql;
use sqlparser::ast::Statement;

#[doc(hidden)]
pub mod revisions;

#[doc(hidden)]
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SqlSourceEvidence {
    Unavailable,
    Other,
    ParseError,
    Definition,
}

#[doc(hidden)]
pub fn classify_sql_source(source: &str) -> SqlSourceEvidence {
    match parse_postgres_sql(source) {
        Ok(statements) if statements.iter().any(defines_sql_object) => {
            SqlSourceEvidence::Definition
        }
        Ok(_) => SqlSourceEvidence::Other,
        Err(_) => SqlSourceEvidence::ParseError,
    }
}

fn defines_sql_object(statement: &Statement) -> bool {
    matches!(
        statement,
        Statement::CreateView(_)
            | Statement::CreateFunction(_)
            | Statement::CreateTrigger(_)
            | Statement::CreateType { .. }
            | Statement::CreateTable(_)
    )
}
