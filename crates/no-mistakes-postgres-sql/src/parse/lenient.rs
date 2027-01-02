use sqlparser::ast::Statement;
use sqlparser::keywords::Keyword;
use sqlparser::tokenizer::{Token, TokenWithSpan};
use std::sync::Arc;

mod chr;
mod chunks;
use chunks::split_statement_tokens;
pub(crate) use chunks::{last_statement_terminator, next_policy_chunk};
pub(super) use chunks::{located_chunks, next_non_ws, skip_ws};
mod create_compat;
pub(super) mod fallback;
mod pg_ast;
pub(super) mod pg_ident;
pub(crate) use pg_ident::{attribute, col_id};
mod query_compat;
mod recover;
pub(super) use recover::failure::column_storage;
pub(crate) use recover::failure::{
    extension_has_version, foreign_server_schema_change, foreign_table_schema_move,
};
pub(super) mod rewrite;
pub(super) mod routine_failures;
mod source;
pub(super) use chr::{expand_chr_encoded_sql, rewrite_chr_tokens};
pub(crate) use recover::{procedural_values, BodyState as ProceduralBodyState};
pub use source::LocatedStatement;
pub(crate) use source::UtilityRecovery;

use rewrite::{rewrite_drop_index_concurrently, rewrite_referential_set_column_lists};

/// Tokenize, rewrite `ON DELETE` column lists on `SET NULL` / `SET DEFAULT`, and
/// `DROP INDEX CONCURRENTLY`, then parse each statement.
///
/// Unparseable `DO $tag$ … $tag$` statements are peeled so schema DDL inside
/// the body can still parse. Remaining unparseable chunks recover `ALTER TABLE`,
/// `CREATE TABLE`, `CREATE [UNIQUE] INDEX`, and DML after PL/pgSQL wrappers.
pub(super) fn parse_postgres_sql_lenient(sql: &str) -> Vec<Statement> {
    parse_with_sources(sql, false, true, false)
        .into_iter()
        .filter(|located| !located.function_projection)
        .map(|located| located.statement)
        .collect()
}

pub fn parse_postgres_body_with_function_sources(sql: &str) -> Vec<LocatedStatement> {
    parse_with_sources(sql, true, false, true)
}

pub fn parse_postgres_sql_with_function_sources(sql: &str) -> Vec<LocatedStatement> {
    parse_with_sources(sql, false, true, false)
}

pub(crate) fn vacuum_chunks_are_valid(tokens: &[TokenWithSpan]) -> bool {
    chunks::located_chunks(tokens).all(|chunk| {
        let head = chunk
            .iter()
            .find(|item| !matches!(item.token, Token::Whitespace(_)));
        !head.is_some_and(|item| keyword_of(&item.token) == Some(Keyword::VACUUM))
            || recover::failure::quiet_utility(chunk)
    })
}

pub fn parse_postgres_sql_lenient_with_sources(
    sql: &str,
    normalized: &str,
) -> Vec<LocatedStatement> {
    parse_with_normalized_sources(sql, normalized, false, true, false, tokenize)
}

pub(super) fn parse_with_sources(
    sql: &str,
    fragment: bool,
    allow_concurrent_detach: bool,
    procedural_body: bool,
) -> Vec<LocatedStatement> {
    let normalized = super::normalize_copy_data(sql);
    parse_with_normalized_sources(
        sql,
        &normalized,
        fragment,
        allow_concurrent_detach,
        procedural_body,
        tokenize,
    )
}

fn tokenize(text: &str) -> Vec<TokenWithSpan> {
    super::unicode::tokenize_escape_continuations(text, false)
}

pub(super) fn parse_with_normalized_sources(
    sql: &str,
    normalized: &str,
    fragment: bool,
    allow_concurrent_detach: bool,
    procedural_body: bool,
    tokens: impl FnOnce(&str) -> Vec<TokenWithSpan>,
) -> Vec<LocatedStatement> {
    let (separated, head_map) = super::distinct_group::separate_with_head_map(normalized);
    let mut located = tokens(&separated);
    let original_heads = super::original_head::OriginalHeads::capture(&located);
    // Capture recursive headers before other compatibility rewrites can change their heads.
    let recursive_views = super::recursive_view::prepare(&mut located);
    let mut located = super::radix_numbers::repair(&located).unwrap_or(located);
    super::normalize_table_queries(&mut located);
    let original_sources = super::ddl_compat::original_sources(&located);
    super::ddl_compat::normalize(&mut located);
    let fetch = super::fetch_expression::prepare(&mut located);
    let row_wildcards = super::row_wildcard::prepare(&mut located);
    if located.is_empty() {
        return fallback::statements(sql, allow_concurrent_detach, procedural_body);
    }
    let mut tokens = located.iter().map(|token| token.token.clone()).collect();
    rewrite_referential_set_column_lists(&mut tokens);
    rewrite_drop_index_concurrently(&mut tokens);
    let mut statements = recover::parse_chunks_with_function_calls(
        split_statement_tokens(tokens),
        &located,
        allow_concurrent_detach,
        procedural_body,
        &recursive_views,
    );
    recursive_views.restore_statements(&mut statements);
    for statement in &mut statements {
        if let Some(tokens) = original_sources.get(&statement.policy_start()) {
            statement.source = Some(Arc::clone(tokens));
        }
    }
    original_heads.restore(sql, normalized, &separated, &head_map, &mut statements);
    for statement in &mut statements {
        super::fetch_expression::restore(&mut statement.statement, &fetch);
        row_wildcards.restore(&mut statement.statement);
        super::named_arguments::rewrite(&mut statement.statement);
    }
    if fragment {
        let source: Arc<[TokenWithSpan]> = located.into();
        for statement in &mut statements {
            if statement.source.is_none() {
                statement.source = Some(Arc::clone(&source));
            }
        }
    }
    statements
}

fn skip_balanced_parens(tokens: &[Token], open_at: usize) -> Option<usize> {
    let mut depth = 0usize;
    let mut index = open_at;
    while index < tokens.len() {
        match &tokens[index] {
            Token::LParen => depth += 1,
            Token::RParen => {
                depth -= 1;
                if depth == 0 {
                    return Some(index + 1);
                }
            }
            _ => {}
        }
        index += 1;
    }
    None
}

pub(super) fn keyword_of(token: &Token) -> Option<Keyword> {
    match token {
        Token::Word(word) => Some(word.keyword),
        _ => None,
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;

/// Preserve raw semicolon ordinals while identifying CREATE RULE action lists
/// in the same pass that collects significant policy tokens.
pub(crate) fn policy_chunks(
    tokens: &[TokenWithSpan],
    track_rules: bool,
) -> impl Iterator<Item = (bool, Vec<&TokenWithSpan>)> {
    let mut boundary = chunks::StatementBoundary::default();
    let mut outer = true;
    tokens
        .split(|t| t.token == Token::SemiColon)
        .map(move |chunk| {
            let starts_outer = outer;
            let code: Vec<_> = chunk
                .iter()
                .filter(|t| !matches!(t.token, Token::Whitespace(_)))
                .inspect(|t| {
                    if track_rules {
                        boundary.terminator(&t.token);
                    }
                })
                .collect();
            outer = track_rules && boundary.terminator(&Token::SemiColon);
            (track_rules && starts_outer, code)
        })
}
