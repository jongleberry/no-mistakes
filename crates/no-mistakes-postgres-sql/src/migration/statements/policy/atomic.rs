use super::{new_kind, statement_start, word, SqlStatementKind};
use crate::fx::FxHashSet;
use crate::parse::{next_policy_chunk, normalize_inherited_alter_table};
use sqlparser::dialect::PostgreSqlDialect;
use sqlparser::keywords::Keyword;
use sqlparser::parser::Parser;
use sqlparser::tokenizer::{Token, TokenWithSpan};

pub(super) fn record(
    tokens: &[TokenWithSpan],
    procedural: bool,
    kinds: &mut Vec<SqlStatementKind>,
) {
    if !tokens.iter().any(|token| word(token, "ATOMIC")) {
        return;
    }
    let parser = Parser::new(&PostgreSqlDialect {}).with_tokens_with_locations(tokens.to_vec());
    let mut regions = vec![(0..tokens.len(), false)];
    let mut seen: FxHashSet<_> = kinds
        .iter()
        .map(|kind| (kind.line, kind.kind.clone()))
        .collect();
    while let Some((region, inside)) = regions.pop() {
        if region.is_empty() {
            continue;
        }
        let start = if procedural && !inside {
            region.start + procedural_head(&tokens[region.clone()]).unwrap_or_default()
        } else {
            region.start
        };
        let chunk = next_policy_chunk(tokens, &parser, start, region.end);
        if let Some((kind, line)) = inside.then(|| classify(&tokens[chunk.head])).flatten() {
            let kind = kind.to_string();
            if seen.insert((line, kind.clone())) {
                kinds.push(SqlStatementKind { kind, line });
            }
        }
        regions.push((chunk.next..region.end, inside));
        if let Some(body) = chunk.body {
            regions.push((body, true));
        }
    }
}

fn classify(tokens: &[TokenWithSpan]) -> Option<(&'static str, usize)> {
    let code: Vec<_> = tokens
        .iter()
        .filter(|token| !matches!(token.token, Token::Whitespace(_)))
        .collect();
    let first = *code.first()?;
    let line = first.span.start.line as usize;
    if let Some(kind) = new_kind(&code) {
        return Some((kind, line));
    }
    if ![
        "CREATE",
        "ALTER",
        "TRUNCATE",
        "DROP",
        "START",
        "COMMIT",
        "ROLLBACK",
        "ABORT",
        "SAVEPOINT",
        "RELEASE",
    ]
    .into_iter()
    .any(|keyword| word(first, keyword))
    {
        return None;
    }
    let tokens = if word(first, "ALTER") {
        let mut code = code.into_iter().cloned().collect::<Vec<_>>();
        crate::parse::rewrite_virtual_generated_columns_located(&mut code);
        normalize_inherited_alter_table(&code).unwrap_or(code)
    } else {
        let mut tokens = tokens.to_vec();
        crate::parse::rewrite_virtual_generated_columns_located(&mut tokens);
        tokens
    };
    let mut parser = Parser::new(&PostgreSqlDialect {}).with_tokens_with_locations(tokens);
    let statement = parser.parse_statement().ok()?;
    if parser.peek_token().token != Token::EOF {
        return None;
    }
    let (kind, _) = super::super::kind_and_parts(&statement, true)?;
    Some((kind, line))
}

fn procedural_head(tokens: &[TokenWithSpan]) -> Option<usize> {
    let code: Vec<_> = tokens
        .iter()
        .take_while(|token| token.token != Token::SemiColon)
        .filter(|token| !matches!(token.token, Token::Whitespace(_)))
        .collect();
    let mut head = statement_start(&code, true)?;
    if code[..head]
        .iter()
        .any(|token| word(token, "FOR") || word(token, "FOREACH"))
        && word(code[head], "SELECT")
    {
        if let Some(after_loop) = top_level_loop(&code[head..]) {
            let candidate = head + after_loop + 1;
            if code
                .get(candidate)
                .is_some_and(|token| word(token, "CREATE"))
            {
                head = candidate;
            }
        }
    }
    let start = code[head];
    tokens.iter().position(|token| std::ptr::eq(token, start))
}

fn top_level_loop(code: &[&TokenWithSpan]) -> Option<usize> {
    let mut depth = 0usize;
    for (index, token) in code.iter().enumerate() {
        match token.token {
            Token::LParen | Token::LBracket => depth += 1,
            Token::RParen | Token::RBracket => depth = depth.saturating_sub(1),
            _ if depth == 0 && word(token, "LOOP") => return Some(index),
            _ => {}
        }
    }
    None
}

pub(super) fn case_action(code: &[&TokenWithSpan]) -> Option<usize> {
    let mut parser = header_parser(code);
    let searched_case = parser.parse_keyword(Keyword::CASE) && parser.parse_keyword(Keyword::WHEN);
    if !searched_case {
        if word(code[0], "CASE") {
            parser.parse_expr().ok()?;
        }
        if !parser.parse_keyword(Keyword::WHEN) {
            return None;
        }
    }
    if searched_case {
        parser.parse_expr().ok()?;
    } else {
        parser.parse_comma_separated(Parser::parse_expr).ok()?;
    }
    parser.parse_keyword(Keyword::THEN).then(|| parser.index())
}

pub(super) fn conditional_action(code: &[&TokenWithSpan], delimiter: &str) -> Option<usize> {
    let mut parser = header_parser(code);
    parser.next_token();
    parser.parse_expr().ok()?;
    if word(&parser.peek_token(), delimiter) {
        parser.next_token();
        return Some(parser.index());
    }
    None
}

fn header_parser(code: &[&TokenWithSpan]) -> Parser<'static> {
    let tokens = code.iter().map(|token| (*token).clone()).collect();
    Parser::new(&PostgreSqlDialect {}).with_tokens_with_locations(tokens)
}
