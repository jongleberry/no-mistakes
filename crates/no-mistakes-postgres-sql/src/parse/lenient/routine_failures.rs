use super::{chunks::located_chunks, keyword_of, parse_with_sources};
use crate::types::SqlUnanalyzableStatement;
use sqlparser::ast::{CreateFunction, CreateFunctionBody, Spanned, Statement};
use sqlparser::dialect::PostgreSqlDialect;
use sqlparser::keywords::Keyword;
use sqlparser::parser::Parser;
use sqlparser::tokenizer::{Token, TokenWithSpan};
use std::collections::BTreeSet;

mod literals;
mod locks;
use literals::Body;

pub fn statement_lines(
    source: &str,
    tokens: &[TokenWithSpan],
    failures: &[SqlUnanalyzableStatement],
) -> Vec<(usize, String)> {
    let source_lines: Vec<_> = source.split_inclusive('\n').collect();
    let mut wrappers = BTreeSet::new();
    let mut lines = Vec::new();
    let hash = |failure: &SqlUnanalyzableStatement| {
        crate::parse::fingerprint_text::short_hash(failure.ratchet_text.split('\0'))
    };
    for chunk in located_chunks(tokens) {
        let Some((start, body, procedural)) = routine_body(chunk, source, &source_lines) else {
            continue;
        };
        wrappers.insert((start.line as usize, start.column as usize));
        lines.extend(
            parse_with_sources(&body.sql, procedural, false, procedural)
                .into_iter()
                .filter_map(|item| item.recovery_failure)
                .filter(|failure| failure.statement_unanalyzable)
                .map(|failure| {
                    (
                        body.source_line(failure.line, failure.column),
                        hash(&failure),
                    )
                }),
        );
    }
    lines.extend(
        failures
            .iter()
            .filter(|failure| {
                failure.statement_unanalyzable
                    && !wrappers.contains(&(failure.line, failure.column))
            })
            .map(|failure| (failure.line, hash(failure))),
    );
    lines.sort_unstable();
    lines
}

fn routine_body(
    tokens: &[TokenWithSpan],
    source: &str,
    source_lines: &[&str],
) -> Option<(sqlparser::tokenizer::Location, Body, bool)> {
    let significant = tokens
        .iter()
        .filter(|token| !matches!(token.token, Token::Whitespace(_)));
    let start = significant.clone().next()?.span.start;
    let kind = routine_kind(significant.clone())?;
    let mut code: Vec<_> = significant.cloned().collect();
    let procedure = keyword_of(&code[kind].token) == Some(Keyword::PROCEDURE);
    if procedure {
        code[kind].token = Token::make_keyword("FUNCTION");
    }
    let bodies = literals::combine(&mut code, source, source_lines);
    let function = parse_declaration(code, procedure)?;
    let language = crate::idents::ident_key(function.language.as_ref()?);
    let procedural = match language.as_str() {
        "plpgsql" => true,
        "sql" => false,
        _ => return None,
    };
    let CreateFunctionBody::AsBeforeOptions {
        body,
        link_symbol: None,
    } = function.function_body?
    else {
        return None;
    };
    let location = body.span().start;
    let body = bodies.into_iter().find(|body| body.start == location)?;
    Some((start, body, procedural))
}

fn parse_declaration(mut code: Vec<TokenWithSpan>, procedure: bool) -> Option<CreateFunction> {
    let mut supplemental = Vec::new();
    loop {
        let mut parser =
            Parser::new(&PostgreSqlDialect {}).with_tokens_with_locations(code.clone());
        let Statement::CreateFunction(function) = parser.parse_statement().ok()? else {
            return None;
        };
        if parser.peek_token().token == Token::EOF {
            return (!procedure || function.return_type.is_none()).then_some(function);
        }
        if procedure {
            return None;
        }
        let start = parser.index();
        let option = keyword_of(&parser.next_token().token)?;
        if supplemental.contains(&option) {
            return None;
        }
        match option {
            Keyword::COST | Keyword::ROWS => {
                parser.parse_number_value().ok()?;
            }
            Keyword::SUPPORT => {
                parser.parse_object_name(false).ok()?;
            }
            _ => return None,
        }
        supplemental.push(option);
        code.drain(start..parser.index());
    }
}

fn routine_kind<'a>(mut tokens: impl Iterator<Item = &'a TokenWithSpan>) -> Option<usize> {
    let mut keyword = || keyword_of(&tokens.next()?.token);
    if keyword() != Some(Keyword::CREATE) {
        return None;
    }
    match keyword()? {
        Keyword::FUNCTION | Keyword::PROCEDURE => Some(1),
        Keyword::OR if keyword() == Some(Keyword::REPLACE) => {
            matches!(keyword(), Some(Keyword::FUNCTION | Keyword::PROCEDURE)).then_some(3)
        }
        _ => None,
    }
}
