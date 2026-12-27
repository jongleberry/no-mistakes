//! Narrow PostgreSQL utility syntax absent from sqlparser's AST/grammar.
//! Unrepresentable metadata uses DISCARD PLANS: neutral in the analysis model,
//! preserving temporary relations, transactions, and prepared statement facts.
//! It never invents table/index names. Original source owns diagnostics.
use sqlparser::dialect::PostgreSqlDialect;
use sqlparser::keywords::Keyword;
use sqlparser::parser::{Parser, ParserError};
use sqlparser::tokenizer::{Token, TokenWithSpan};

mod analyze;
mod comment;
pub(crate) use comment::{comment_function_signature, relation_object_comment};
mod materialized_view;
mod merge_default;
pub(crate) use materialized_view::suffix_start as data_suffix;
pub(crate) use merge_default::{is_default_values, prepare_merge_defaults};
mod metadata;
pub(crate) use metadata::column_settings;
mod sequence;
mod set_schema;
pub(crate) use index_only::has_only as create_index_has_only;
pub(super) use index_only::original_sources;
pub(crate) use sequence::sequence_owner;
mod index_attach;
pub(crate) use index_attach::parse as parse_index_attach;
mod index_only;
mod index_rename;
pub(crate) use index_rename::if_exists as index_rename_if_exists;
mod table_like;
pub(crate) use table_like::copies as table_like_copies;
pub(crate) use table_like::rewrite as rewrite_table_like;
mod inline_not_null;
pub(crate) use inline_not_null::columns as noninheritable_inline_not_null_columns;
mod table_star;
mod trigger;
pub(crate) use materialized_view::without_data as materialized_view_without_data;
pub(crate) use trigger::arguments as trigger_arguments;

pub(super) fn normalize(tokens: &mut Vec<TokenWithSpan>) {
    let mut output = Vec::with_capacity(tokens.len());
    for chunk in tokens.split_inclusive(|token| token.token == Token::SemiColon) {
        if let Some(start) = materialized_view::suffix_start(chunk) {
            output.extend_from_slice(&chunk[..start]);
            output.extend(
                chunk
                    .last()
                    .filter(|token| token.token == Token::SemiColon)
                    .cloned(),
            );
            continue;
        }
        let mut head = chunk
            .iter()
            .filter(|token| !matches!(token.token, Token::Whitespace(_)));
        let candidate = match (head.next(), head.next()) {
            (Some(first), Some(_)) if word(first, "MERGE") || word(first, "WITH") => {
                head.any(|t| word(t, "DEFAULT"))
            }
            (Some(first), Some(_)) if word(first, "ANALYZE") => true,
            (Some(first), Some(second)) if set_schema::is_candidate(first, second) => true,
            (Some(first), Some(second)) if word(first, "COMMENT") => word(second, "ON"),
            (Some(first), Some(second)) if word(first, "ALTER") => {
                word(second, "INDEX")
                    || word(second, "TEXT")
                    || word(second, "TABLE")
                    || word(second, "SEQUENCE")
            }
            (Some(first), Some(second)) if word(first, "CREATE") => {
                word(second, "INDEX")
                    || word(second, "UNIQUE")
                    || word(second, "TRIGGER")
                    || word(second, "OR")
                    || word(second, "CONSTRAINT")
                    || (["TABLE", "TEMP", "TEMPORARY", "UNLOGGED"]
                        .iter()
                        .any(|kind| word(second, kind))
                        && head.any(|token| word(token, "LIKE")))
            }
            _ => false,
        };
        if !candidate {
            output.extend_from_slice(chunk);
            continue;
        }
        let code: Vec<_> = chunk
            .iter()
            .filter(|token| {
                !matches!(
                    token.token,
                    Token::Whitespace(_) | Token::SemiColon | Token::EOF
                )
            })
            .cloned()
            .collect();
        // PostgreSQL rejects zero-length quoted identifiers. Do not let a native
        // metadata parser accept them and turn malformed DDL into a safe marker.
        if code
            .iter()
            .any(|token| matches!(&token.token, Token::Word(word) if word.value.is_empty()))
        {
            output.extend_from_slice(chunk);
            continue;
        }
        let replacement = analyze::rewrite(&code)
            .or_else(|| merge_default::rewrite(&code))
            .or_else(|| set_schema::rewrite(&code))
            .or_else(|| trigger::rewrite(&code))
            .or_else(|| normalize_inherited_alter_table(&code))
            .or_else(|| table_like::rewrite(&code))
            .or_else(|| sequence::rewrite(&code))
            .or_else(|| index_rename::rewrite(&code))
            .or_else(|| rewrite(&code))
            .or_else(|| comment::rewrite(&code))
            .or_else(|| {
                metadata::validate(&code).then(|| {
                    ["DISCARD", "PLANS"]
                        .map(|word| TokenWithSpan {
                            token: Token::make_keyword(word),
                            span: code[0].span,
                        })
                        .to_vec()
                })
            });
        if let Some(replacement) = replacement {
            output.extend(replacement);
            if let Some(last) = chunk.last().filter(|token| token.token == Token::SemiColon) {
                output.push(last.clone());
            }
        } else {
            output.extend_from_slice(chunk);
        }
    }
    *tokens = output;
}

pub(crate) fn normalize_inherited_alter_table(
    code: &[TokenWithSpan],
) -> Option<Vec<TokenWithSpan>> {
    if let Some(rewritten) = inline_not_null::rewrite(code) {
        Some(table_star::rewrite(&rewritten).unwrap_or(rewritten))
    } else {
        table_star::rewrite(code)
    }
}

fn rewrite(code: &[TokenWithSpan]) -> Option<Vec<TokenWithSpan>> {
    let mut parser = Parser::new(&PostgreSqlDialect {}).with_tokens_with_locations(code.to_vec());
    if parser.parse_keywords(&[Keyword::COMMENT, Keyword::ON, Keyword::FUNCTION]) {
        let (start, end, _) = comment::function_signature(code)?;
        let rewritten: Vec<_> = code[..start].iter().chain(&code[end..]).cloned().collect();
        let mut check =
            Parser::new(&PostgreSqlDialect {}).with_tokens_with_locations(rewritten.clone());
        check.parse_statement().ok()?;
        return (check.peek_token().token == Token::EOF).then_some(rewritten);
    }
    if parser.parse_keyword(Keyword::CREATE) {
        let _ = parser.parse_keyword(Keyword::UNIQUE);
        if !parser.parse_keyword(Keyword::INDEX) {
            return None;
        }
        // ONLY belongs directly after the index's ON, before its table name.
        let at = code
            .windows(2)
            .position(|pair| word(&pair[0], "ON") && word(&pair[1], "ONLY"))?
            + 1;
        let rewritten: Vec<_> = code
            .iter()
            .enumerate()
            .filter(|(index, _)| *index != at)
            .map(|(_, token)| token.clone())
            .collect();
        // A malformed modifier must not be reinterpreted as a table named ONLY.
        return Some(rewritten);
    }
    None
}

fn word(token: &TokenWithSpan, expected: &str) -> bool {
    matches!(&token.token, Token::Word(word) if word.quote_style.is_none() && word.value.eq_ignore_ascii_case(expected))
}

fn expect_end(parser: &mut Parser<'_>) -> Result<(), ParserError> {
    parser.expect_token(&Token::EOF).map(|_| ())
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod tests;
