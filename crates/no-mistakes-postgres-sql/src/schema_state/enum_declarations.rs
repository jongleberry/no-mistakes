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
    /// None when any label cannot be read as a complete string literal.
    pub labels: Option<Vec<String>>,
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

/// Read top-level enums and recover declarations in procedural or unparsed spans.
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
    for span in &found.unread {
        let text = &sql[span.start.offset..span.end.offset];
        fallback::collect(text, span.start.line, &mut found.declared);
    }
    found
}

mod fallback;

fn declaration(sql: &str, line: usize) -> Option<SqlEnumDeclaration> {
    match crate::parse::parse_postgres_sql(sql).ok()?.pop()? {
        Statement::CreateType {
            name,
            representation: Some(UserDefinedTypeRepresentation::Enum { labels }),
        } => Some(SqlEnumDeclaration {
            name: qualified_name(&name)?,
            // sqlparser accepts identifiers here too, but PostgreSQL labels are strings.
            labels: labels
                .into_iter()
                .map(|label| (label.quote_style == Some('\'')).then_some(label.value))
                .collect(),
            line,
        }),
        _ => None,
    }
}
