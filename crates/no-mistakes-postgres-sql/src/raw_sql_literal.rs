//! Decide whether a literal string or template text parses as PostgreSQL statements.
use crate::parse::PreparedSql;
use sqlparser::tokenizer::{Token, TokenWithSpan, Whitespace};

mod select;
mod settings;
mod signal;
mod statement;

#[cfg(test)]
mod table_tests;
#[cfg(test)]
mod tests;

pub(super) struct StatementSlice<'a> {
    pub(super) tokens: &'a [TokenWithSpan],
    pub(super) terminated: bool,
    pub(super) has_comment: bool,
}

/// Returns `true` when `text` parses strictly as one or more PostgreSQL statements,
/// excluding non-PostgreSQL `sqlparser` dialect forms and short prose forms.
pub fn text_parses_as_sql_statements(text: &str) -> bool {
    let prepared = PreparedSql::new(text);
    let Ok(statements) = prepared.parse() else {
        return false;
    };
    if statements.is_empty() || is_single_bare_token(prepared.tokens()) {
        return false;
    }
    let slices = split_statement_slices(prepared.tokens());
    let fallback = StatementSlice::from_tokens(prepared.tokens(), false);
    statements.iter().enumerate().any(|(idx, stmt)| {
        let slice = slices
            .get(idx)
            .filter(|_| slices.len() == statements.len())
            .unwrap_or(&fallback);
        statement::is_valid_postgres_statement(stmt, slice) && signal::has_sql_signal(stmt, slice)
    })
}

impl<'a> StatementSlice<'a> {
    fn from_tokens(tokens: &'a [TokenWithSpan], terminated: bool) -> Self {
        let has_comment = tokens.iter().any(|t| {
            matches!(
                t.token,
                Token::Whitespace(
                    Whitespace::SingleLineComment { .. } | Whitespace::MultiLineComment(_)
                )
            )
        });
        Self {
            tokens,
            terminated,
            has_comment,
        }
    }

    pub(super) fn code_tokens(&self) -> impl Iterator<Item = &Token> {
        self.tokens
            .iter()
            .map(|t| &t.token)
            .filter(|t| !matches!(t, Token::Whitespace(_) | Token::SemiColon | Token::EOF))
    }
}

pub(super) fn is_uppercase_ascii(word: &str) -> bool {
    word.bytes().any(|b| b.is_ascii_alphabetic())
        && word
            .bytes()
            .all(|b| !b.is_ascii_alphabetic() || b.is_ascii_uppercase())
}

fn split_statement_slices(tokens: &[TokenWithSpan]) -> Vec<StatementSlice<'_>> {
    let mut slices = Vec::new();
    let mut start = 0;
    for (idx, token) in tokens.iter().enumerate() {
        if matches!(token.token, Token::SemiColon) {
            push_if_non_empty(&mut slices, &tokens[start..idx], true);
            start = idx + 1;
        }
    }
    push_if_non_empty(&mut slices, &tokens[start..], false);
    slices
}

fn push_if_non_empty<'a>(
    slices: &mut Vec<StatementSlice<'a>>,
    tokens: &'a [TokenWithSpan],
    terminated: bool,
) {
    let slice = StatementSlice::from_tokens(tokens, terminated);
    if slice.code_tokens().next().is_some() {
        slices.push(slice);
    }
}

fn is_single_bare_token(tokens: &[TokenWithSpan]) -> bool {
    let mut code_tokens = 0usize;
    let mut has_comment = false;
    for token in tokens {
        match &token.token {
            Token::Whitespace(
                Whitespace::SingleLineComment { .. } | Whitespace::MultiLineComment(_),
            ) => has_comment = true,
            Token::Whitespace(_) | Token::EOF => {}
            _ => {
                code_tokens += 1;
                if code_tokens > 1 {
                    return false;
                }
            }
        }
    }
    code_tokens <= 1 && !has_comment
}
