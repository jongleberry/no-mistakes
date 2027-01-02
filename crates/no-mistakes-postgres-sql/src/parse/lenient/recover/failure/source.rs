use crate::parse::fingerprint_text;
use crate::types::SqlUnanalyzableStatement;
use sqlparser::tokenizer::{Token, TokenWithSpan};

pub(super) fn is_cascade_drop(tokens: &[TokenWithSpan]) -> bool {
    let mut code: Vec<_> = tokens
        .iter()
        .filter(|token| !matches!(token.token, Token::Whitespace(_) | Token::EOF))
        .collect();
    if code
        .last()
        .is_some_and(|token| token.token == Token::SemiColon)
    {
        code.pop();
    }
    let is_word = |token: &TokenWithSpan, expected: &str| {
        matches!(
            &token.token,
            Token::Word(word)
                if word.quote_style.is_none() && word.value.eq_ignore_ascii_case(expected)
        )
    };
    code.len() >= 3
        && code.first().is_some_and(|token| is_word(token, "DROP"))
        && code.last().is_some_and(|token| is_word(token, "CASCADE"))
}

pub(in super::super::super) fn failed_source(
    sql: &str,
    line: usize,
    column: usize,
    ordinal: usize,
) -> SqlUnanalyzableStatement {
    source_failure(
        sql,
        line,
        column,
        ordinal,
        fingerprint_text::from_source(sql, true).join("\0"),
    )
}

pub(super) fn source_failure(
    sql: &str,
    line: usize,
    column: usize,
    ordinal: usize,
    ratchet_text: String,
) -> SqlUnanalyzableStatement {
    let masked = crate::statements::mask_quoted_sql(sql);
    let start = sql
        .char_indices()
        .zip(masked.chars())
        .find_map(|((offset, _), character)| (!character.is_whitespace()).then_some(offset))
        .unwrap_or(0);
    SqlUnanalyzableStatement {
        error_line: None,
        line,
        column,
        ratchet_text,
        head: sql[start..]
            .split_whitespace()
            .take(8)
            .collect::<Vec<_>>()
            .join(" "),
        valid_unsupported: false,
        unsupported_index: None,
        procedural_body: false,
        beside_unread: false,
        source_order: vec![ordinal],
        insert_keyword_count: crate::statements::insert_keyword_count(&masked),
        recovered_insert_count: 0,
        has_top_level_not_exists: crate::statements::has_top_level_not_exists_in(sql),
        schema_unanalyzable: true,
        rolled_back_for_replay: false,
        statement_unanalyzable: true,
        cascade_drop: false,
        drop_routine: false,
        restricted_routine_schemas: None,
        preserves_table_presence: false,
        unknown_explain_may_write: None,
        column_scope: Default::default(),
    }
}
