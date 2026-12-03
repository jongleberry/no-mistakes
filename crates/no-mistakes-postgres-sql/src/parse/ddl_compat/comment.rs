//! PostgreSQL COMMENT accepts dollar strings and newline-joined SQL literals.
use super::word;
use sqlparser::dialect::PostgreSqlDialect;
use sqlparser::parser::Parser;
use sqlparser::tokenizer::{Token, TokenWithSpan};
use std::borrow::Borrow;

pub(super) fn rewrite(code: &[TokenWithSpan]) -> Option<Vec<TokenWithSpan>> {
    if !code.first().is_some_and(|token| word(token, "COMMENT")) {
        return None;
    }
    let at = code.iter().rposition(|token| word(token, "IS"))? + 1;
    let literals = &code[at..];
    let first = literals.first()?;
    if literals.len() == 1 && !matches!(first.token, Token::DollarQuotedString(_)) {
        return None;
    }
    let value = string_constant(literals)?;
    let mut rewritten = code[..at].to_vec();
    rewritten.push(TokenWithSpan::new(
        Token::SingleQuotedString(value),
        first.span,
    ));
    let rewritten = super::rewrite(&rewritten).unwrap_or(rewritten);
    let mut parser =
        Parser::new(&PostgreSqlDialect {}).with_tokens_with_locations(rewritten.clone());
    let valid = parser.parse_statement().is_ok() && parser.peek_token().token == Token::EOF;
    if valid {
        Some(rewritten)
    } else if super::metadata::validate(&rewritten) {
        // Trigger comments have no native AST; the normal metadata path owns them.
        Some(
            ["DISCARD", "PLANS"]
                .map(|value| TokenWithSpan::new(Token::make_keyword(value), code[0].span))
                .to_vec(),
        )
    } else {
        None
    }
}

pub(super) fn string_constant<T: Borrow<TokenWithSpan>>(
    tokens: impl IntoIterator<Item = T>,
) -> Option<String> {
    let mut tokens = tokens.into_iter();
    let first = tokens.next()?;
    let first = first.borrow();
    let (mut text, concatenate) = match &first.token {
        Token::DollarQuotedString(value) => (value.value.clone(), false),
        Token::SingleQuotedString(value) => (value.clone(), true),
        Token::EscapedStringLiteral(value) | Token::UnicodeStringLiteral(value) => {
            (value.clone(), false)
        }
        _ => return None,
    };
    let mut previous_end = first.span.end.line;
    for token in tokens {
        let token = token.borrow();
        let Token::SingleQuotedString(next) = &token.token else {
            return None;
        };
        if !concatenate || previous_end >= token.span.start.line {
            return None;
        }
        text.push_str(next);
        previous_end = token.span.end.line;
    }
    Some(text)
}

use sqlparser::ast::{FunctionDesc, Ident, ObjectName, Statement};
use sqlparser::keywords::Keyword;
use sqlparser::parser::ParserError;

pub(crate) fn comment_function_signature(tokens: &[TokenWithSpan]) -> Option<FunctionDesc> {
    let code: Vec<_> = tokens
        .iter()
        .filter(|token| {
            !matches!(
                token.token,
                Token::Whitespace(_) | Token::SemiColon | Token::EOF
            )
        })
        .cloned()
        .collect();
    if !code.first().is_some_and(|token| word(token, "COMMENT"))
        || !code.get(1).is_some_and(|token| word(token, "ON"))
        || !code.get(2).is_some_and(|token| word(token, "FUNCTION"))
    {
        return None;
    }
    function_signature(&code).map(|(_, _, desc)| desc)
}

pub(super) fn function_signature(code: &[TokenWithSpan]) -> Option<(usize, usize, FunctionDesc)> {
    let start = code.iter().position(|token| token.token == Token::LParen)?;
    let mut depth = 0;
    let end = code
        .iter()
        .enumerate()
        .skip(start)
        .find_map(|(at, token)| {
            match token.token {
                Token::LParen => depth += 1,
                Token::RParen => depth -= 1,
                _ => {}
            }
            (depth == 0).then_some(at + 1)
        })?;
    let signature = [Token::make_keyword("DROP"), Token::make_keyword("FUNCTION")]
        .into_iter()
        .chain(code[3..end].iter().map(|token| token.token.clone()))
        .collect();
    let mut parser = Parser::new(&PostgreSqlDialect {}).with_tokens(signature);
    let Statement::DropFunction(drop) = parser.parse_statement().ok()? else {
        return None;
    };
    super::expect_end(&mut parser).ok()?;
    Some((start, end, drop.func_desc.into_iter().next()?))
}

type RelationObjectComment = (ObjectName, bool, Ident, Option<String>);

pub(crate) fn relation_object_comment(tokens: &[TokenWithSpan]) -> Option<RelationObjectComment> {
    if !tokens
        .iter()
        .find(|token| !matches!(token.token, Token::Whitespace(_)))
        .is_some_and(|token| word(token, "COMMENT"))
    {
        return None;
    }
    let mut parser = Parser::new(&PostgreSqlDialect {}).with_tokens_with_locations(tokens.to_vec());
    if !parser.parse_keywords(&[Keyword::COMMENT, Keyword::ON]) {
        return None;
    }
    let comment = parse_relation_object(&mut parser).ok()?;
    let _ = parser.consume_token(&Token::SemiColon);
    super::expect_end(&mut parser).ok()?;
    Some(comment)
}

pub(super) fn parse_relation_object(
    parser: &mut Parser<'_>,
) -> Result<RelationObjectComment, ParserError> {
    let trigger = parser.parse_keyword(Keyword::TRIGGER);
    if !trigger {
        parser.expect_keyword_is(Keyword::POLICY)?;
    }
    let name = parser.parse_identifier()?;
    parser.expect_keyword_is(Keyword::ON)?;
    let table = parser.parse_object_name(false)?;
    parser.expect_keyword_is(Keyword::IS)?;
    let comment =
        if parser.parse_keyword(Keyword::NULL) {
            None
        } else {
            let tokens = std::iter::from_fn(|| {
                (!matches!(parser.peek_token_ref().token, Token::EOF | Token::SemiColon))
                    .then(|| parser.next_token())
            });
            Some(string_constant(tokens).ok_or_else(|| {
                ParserError::ParserError("expected a COMMENT string or NULL".into())
            })?)
        };
    Ok((table, trigger, name, comment))
}
