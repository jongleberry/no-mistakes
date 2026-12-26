//! PostgreSQL source-only utility clauses absent from sqlparser's AST.
use super::{Keyword as K, Parser, ParserError, Token};
use sqlparser::ast::Statement;
use sqlparser::parser::IsOptional;

pub(super) fn parse(p: &mut Parser<'_>) -> Option<Result<Statement, ParserError>> {
    if p.parse_keywords(&[K::CREATE, K::UNLOGGED, K::SEQUENCE]) {
        return Some(p.parse_create_sequence(false));
    }
    if p.parse_keywords(&[K::CREATE, K::DOMAIN]) {
        return Some(domain(p));
    }
    if !p.peek_keyword(K::CREATE) {
        return None;
    }
    let mut offset = 1;
    if matches!(&p.peek_nth_token_ref(1).token, Token::Word(w) if w.keyword == K::OR) {
        offset += 2;
    }
    if matches!(&p.peek_nth_token_ref(offset).token, Token::Word(w) if matches!(w.keyword, K::TEMP | K::TEMPORARY))
    {
        offset += 1;
    }
    let Token::Word(word) = &p.peek_nth_token_ref(offset).token else {
        return None;
    };
    match word.keyword {
        K::VIEW => {
            p.next_token();
            Some(view(p))
        }
        K::FUNCTION => Some(super::routine::parse(
            p,
            word.value.eq_ignore_ascii_case("PROCEDURE"),
        )),
        _ => None,
    }
}

fn domain(p: &mut Parser<'_>) -> Result<Statement, ParserError> {
    p.parse_object_name(false)?;
    let _ = p.parse_keyword(K::AS);
    p.parse_data_type()?;
    let (mut has_collate, mut has_default) = (false, false);
    loop {
        if p.parse_keyword(K::COLLATE) {
            if has_collate {
                return Err(ParserError::ParserError(
                    "Repeated COLLATE in CREATE DOMAIN".into(),
                ));
            }
            has_collate = true;
            p.parse_object_name(false)?;
        } else if p.peek_keyword(K::DEFAULT) {
            if has_default {
                return Err(ParserError::ParserError(
                    "Repeated DEFAULT in CREATE DOMAIN".into(),
                ));
            }
            has_default = true;
            // Parse inside ColumnDefinition state so trailing NOT NULL or COLLATE stays a domain clause.
            p.parse_optional_column_option()?;
        } else if p.peek_keyword(K::CONSTRAINT)
            || p.peek_keyword(K::CHECK)
            || p.peek_keyword(K::NULL)
            || p.peek_keyword(K::NOT)
        {
            if p.parse_keyword(K::CONSTRAINT) {
                p.parse_identifier()?;
            }
            if p.parse_keyword(K::CHECK) {
                p.parse_parenthesized(|p| p.parse_expr())?;
            } else {
                let _ = p.parse_keyword(K::NOT);
                p.expect_keyword_is(K::NULL)?;
            }
        } else {
            break;
        }
    }
    Ok(super::utility::marker())
}

fn view(p: &mut Parser<'_>) -> Result<Statement, ParserError> {
    let view = p.parse_create()?;
    if p.parse_keyword(K::WITH) {
        let _ = p.parse_one_of_keywords(&[K::LOCAL, K::CASCADED]);
        p.expect_keywords(&[K::CHECK, K::OPTION])?;
    }
    Ok(view)
}

// Validate storage clauses before omitting them from the query AST. The
// original source and its locations remain available to the projection.
pub(super) fn storage(
    code: &[sqlparser::tokenizer::TokenWithSpan],
) -> Option<Vec<sqlparser::tokenizer::TokenWithSpan>> {
    let mut p =
        Parser::new(&super::PostgresSourceDialect).with_tokens_with_locations(code.to_vec());
    if !p.parse_keywords(&[K::CREATE, K::MATERIALIZED, K::VIEW]) {
        return None;
    }
    let _ = p.parse_keywords(&[K::IF, K::NOT, K::EXISTS]);
    p.parse_object_name(false).ok()?;
    p.parse_parenthesized_column_list(IsOptional::Optional, false)
        .ok()?;
    let end = p.index();
    if p.parse_keyword(K::USING) {
        p.parse_identifier().ok()?;
    }
    p.parse_options(K::WITH).ok()?;
    if p.parse_keyword(K::TABLESPACE) {
        p.parse_identifier().ok()?;
    }
    if end == p.index() || !p.peek_keyword(K::AS) {
        return None;
    }
    Some(
        code[..end]
            .iter()
            .chain(&code[p.index()..])
            .cloned()
            .collect(),
    )
}
