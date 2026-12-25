//! The enum types that one SQL source declares, without replaying a schema.
use super::extract::qualified_name;
use super::SqlQualifiedName;
use crate::source::{
    parse_postgres_source, PostgresSqlSource, PostgresSqlSpan, PostgresSqlStatementKind,
};
use sqlparser::ast::{Statement, UserDefinedTypeRepresentation};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SqlEnumDeclaration {
    pub name: SqlQualifiedName,
    pub labels: Vec<String>,
    /// 1-based line of `CREATE`.
    pub line: usize,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SqlEnumDeclarations {
    pub declared: Vec<SqlEnumDeclaration>,
    /// Source that can hold more declarations: `DO` blocks, whose body is
    /// procedural code, and text that does not parse.
    pub unread: Vec<PostgresSqlSpan>,
}

/// Reads each `CREATE TYPE … AS ENUM` that is a statement of its own.
pub fn enum_declarations(sql: &str) -> SqlEnumDeclarations {
    let facts = parse_postgres_source(&PostgresSqlSource {
        sql: sql.to_string(),
        file_name: None,
    });
    let mut found = SqlEnumDeclarations::default();
    for statement in facts.statements {
        match statement.facts {
            PostgresSqlStatementKind::DoBlock { .. } => found.unread.push(statement.span),
            PostgresSqlStatementKind::Other => {
                let line = statement.span.start.line;
                found.declared.extend(declaration(&statement.sql, line));
            }
            _ => {}
        }
    }
    let failed = facts.diagnostics.into_iter();
    found.unread.extend(failed.filter_map(|failed| failed.span));
    found
}

fn declaration(sql: &str, line: usize) -> Option<SqlEnumDeclaration> {
    match crate::parse::parse_postgres_sql(sql).ok()?.pop()? {
        Statement::CreateType {
            name,
            representation: Some(UserDefinedTypeRepresentation::Enum { labels }),
        } => Some(SqlEnumDeclaration {
            name: qualified_name(&name)?,
            labels: labels.into_iter().map(|label| label.value).collect(),
            line,
        }),
        _ => None,
    }
}
