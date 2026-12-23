//! Read or write classification of SQL text, taken from its syntax alone.
use serde::Serialize;
use sqlparser::tokenizer::Token;

pub(crate) mod ast;
mod text;
mod write_kind;
pub use write_kind::direct_write_kind;

/// What a SQL text does to the database, as far as its syntax shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum SqlAccess {
    Read,
    Write,
    Unknown,
}

impl SqlAccess {
    /// A write if any part writes, a read only if every part is a read.
    fn all(parts: impl IntoIterator<Item = Self>) -> Self {
        let mut combined = None;
        for part in parts {
            combined = Some(match (combined, part) {
                (Some(Self::Write), _) | (_, Self::Write) => Self::Write,
                (Some(Self::Unknown), _) | (_, Self::Unknown) => Self::Unknown,
                _ => Self::Read,
            });
        }
        combined.unwrap_or(Self::Unknown)
    }

    /// Unknown SQL may write, so it cannot leave a read standing.
    fn unresolved(self) -> Self {
        Self::all([self, Self::Unknown])
    }
}

/// The extractor's stand-in for SQL, or a value, that it could not read.
fn is_placeholder(word: &str) -> bool {
    word.contains("sql_placeholder_")
}

/// Classify `sql`. `may_continue` says the executed SQL can be longer than
/// this text, so a statement may start after its last `;`.
pub fn classify_sql_access(sql: &str, may_continue: bool) -> SqlAccess {
    let (mut tokens, lexical_error) = crate::parse::lex_postgres_tokens(sql);
    tokens.retain(|token| !matches!(token.token, Token::Whitespace(_)));
    let parsed = lexical_error
        .is_none()
        .then(|| crate::parse::parse_postgres_sql(sql).ok())
        .flatten()
        .filter(|statements| !statements.is_empty());
    let access = match parsed {
        Some(statements) => SqlAccess::all(statements.iter().map(ast::statement)),
        None => SqlAccess::all(text::statements(&tokens).map(text::statement)),
    };
    let open = may_continue || lexical_error.is_some();
    match tokens.last() {
        Some(last) if open && last.token == Token::SemiColon => access.unresolved(),
        _ => access,
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
