//! Complete a fragment into a statement the PostgreSQL parser accepts.
use super::OUTER;
use crate::parse::{lex_postgres_tokens, parse_postgres_sql};
use sqlparser::ast::Statement;
use sqlparser::keywords::Keyword;
use sqlparser::tokenizer::Token;

/// Words that begin a whole statement. Such text must parse as written, as the
/// body of a `WITH` whose first name is one of these words, or as a condition
/// on a column or table of that name.
const STATEMENTS: &[&str] = &[
    "alter", "call", "comment", "copy", "create", "delete", "drop", "explain", "grant", "insert",
    "lock", "merge", "revoke", "select", "table", "truncate", "update", "values", "with",
];
/// Words that stand alone as a fragment and name nothing.
const CONSTANTS: &[&str] = &[
    "asc",
    "current_date",
    "current_time",
    "current_timestamp",
    "current_user",
    "default",
    "desc",
    "false",
    "localtime",
    "localtimestamp",
    "null",
    "session_user",
    "true",
];

/// The statements of `sql`, and how many lines were added before it.
pub(super) fn parse(sql: &str) -> Option<(Vec<Statement>, u32)> {
    let (tokens, error) = lex_postgres_tokens(sql);
    if error.is_some() {
        return None;
    }
    let words: Vec<_> = tokens
        .iter()
        .map(|token| &token.token)
        .filter(|token| !matches!(token, Token::Whitespace(_) | Token::SemiColon))
        .collect();
    let Some(first) = words.first() else {
        return Some((Vec::new(), 0));
    };
    if let Ok(statements) = parse_postgres_sql(sql) {
        return Some((statements, 0));
    }
    complete(first, &words, sql).map(|statements| (statements, 1))
}

/// Complete a fragment with text on a line of its own, so that every column
/// stays the one in `sql`.
fn complete(first: &Token, words: &[&Token], sql: &str) -> Option<Vec<Statement>> {
    let lead = match first {
        Token::Word(word) if word.quote_style.is_none() => word.value.to_ascii_lowercase(),
        _ => String::new(),
    };
    // One word says nothing about whether it names a table or a column.
    if matches!(words, [Token::Word(_)]) {
        return CONSTANTS.contains(&lead.as_str()).then(Vec::new);
    }
    let wrapped =
        |prefix: &str, suffix: &str| parse_postgres_sql(&format!("{prefix}\n{sql}{suffix}")).ok();
    let outer = format!("SELECT * FROM {OUTER} ");
    match lead.as_str() {
        "join" | "inner" | "left" | "right" | "full" | "cross" | "natural" | "where" | "group"
        | "having" | "order" | "limit" | "offset" | "window" | "for" => wrapped(&outer, ""),
        "union" | "intersect" | "except" => wrapped("SELECT 1 ", ""),
        "and" | "or" => wrapped(&format!("{outer}WHERE TRUE "), ""),
        "from" => wrapped("SELECT * ", ""),
        // `ON CONFLICT` follows an insert; a join condition follows a join.
        "on" => wrapped(&format!("INSERT INTO {OUTER} DEFAULT VALUES "), "")
            .or_else(|| wrapped(&format!("{outer}JOIN {OUTER} AS __nm_joined "), "")),
        word if STATEMENTS.contains(&word) => {
            cte_list(sql).or_else(|| wrapped(&format!("{outer}WHERE "), ""))
        }
        _ if words.first() == Some(&&Token::Comma) => wrapped("SELECT 1 ", ""),
        _ => wrapped(&format!("{outer}WHERE "), "")
            .or_else(|| wrapped(&format!("{outer}ORDER BY "), ""))
            .or_else(|| select_list(words, sql))
            .or_else(|| cte_list(sql)),
    }
}

/// Whether `sql` starts with a comma and names a relation when it follows a
/// table.
pub(super) fn may_list_tables(sql: &str) -> bool {
    let (tokens, _) = lex_postgres_tokens(sql);
    let first = tokens
        .iter()
        .find(|token| !matches!(token.token, Token::Whitespace(_)));
    // No table list is sorted.
    let sorted = tokens.iter().any(|token| {
        matches!(&token.token, Token::Word(word)
            if matches!(word.keyword, Keyword::ASC | Keyword::DESC))
    });
    if sorted || first.is_none_or(|token| token.token != Token::Comma) {
        return false;
    }
    parse_postgres_sql(&format!("SELECT * FROM {OUTER} {sql}"))
        .is_ok_and(|statements| !super::visitor::collect(&statements).relations.is_empty())
}

/// `name AS (...)`, the body of a `WITH`.
fn cte_list(sql: &str) -> Option<Vec<Statement>> {
    parse_postgres_sql(&format!("WITH\n{sql} SELECT 1")).ok()
}

/// A select list is only believed with a comma or an `AS`: `hello world` is
/// otherwise a column named `hello` with the alias `world`.
fn select_list(words: &[&Token], sql: &str) -> Option<Vec<Statement>> {
    let listed = words.iter().any(|token| match token {
        Token::Comma => true,
        Token::Word(word) => word.keyword == Keyword::AS,
        _ => false,
    });
    listed
        .then(|| parse_postgres_sql(&format!("SELECT\n{sql} FROM {OUTER}")).ok())
        .flatten()
}
