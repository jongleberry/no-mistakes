//! Recover the declaration boundary without mistaking query aliases for bodies.
use super::{keyword, Keyword, Parser, Token};
mod case;
mod end_alias;

pub(crate) fn end(parser: &Parser<'_>, start: usize) -> usize {
    body_end(parser, start, false)
}

pub(in crate::source) fn catalog_end(parser: &Parser<'_>) -> usize {
    body_end(parser, parser.index(), true)
}

fn body_end(parser: &Parser<'_>, start: usize, catalog: bool) -> usize {
    let mut depth: usize = 0;
    let mut cases = Vec::new();
    let mut parentheses: usize = 0;
    let mut declaration = false;
    let mut index = start;
    let mut child_start = start;
    let mut unclosed_end = None;
    let mut aliases = Vec::new();
    loop {
        let token = parser.token_at(index);
        if token.token == Token::EOF {
            return if catalog {
                index
            } else {
                unclosed_end.unwrap_or(index)
            };
        }
        match token.token {
            Token::LParen => parentheses += 1,
            Token::RParen => parentheses = parentheses.saturating_sub(1),
            _ => {}
        }
        if keyword(&token.token, Keyword::CREATE) && child_boundary(parser, index) {
            declaration = declaration_start(parser, index);
        } else if token.token == Token::SemiColon {
            declaration = false;
            child_start = next(parser, index);
            aliases.clear();
        }
        // BEGIN and ATOMIC are unreserved PostgreSQL identifiers. Only the
        // initial body, child boundary, and nested declaration introduce blocks.
        let block = keyword(&token.token, Keyword::BEGIN)
            && parentheses == 0
            && (depth == 0
                || (declaration || child_boundary(parser, index))
                    && keyword(&parser.token_at(next(parser, index)).token, Keyword::ATOMIC));
        let procedural_block =
            catalog && procedural_block_start(&token.token, index == child_start, parentheses);
        if block || procedural_block {
            declaration = false;
            depth += 1;
            child_start = next(parser, index);
            if block {
                child_start = next(parser, child_start);
            }
            aliases.clear();
        } else if keyword(&token.token, Keyword::CASE) && case::is_expression(parser, index) {
            cases.push(parentheses);
        } else if keyword(&token.token, Keyword::END) && !label(parser, index) {
            if cases.last() == Some(&parentheses) && !child_boundary(parser, index) {
                cases.pop();
            } else if end_alias::continues_query(
                parser,
                child_start,
                index,
                &aliases,
                parentheses == 0,
            ) {
                aliases.push(index);
                if depth == 1 && parser.token_at(next(parser, index)).token == Token::SemiColon {
                    unclosed_end.get_or_insert(index);
                }
            } else {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return index;
                }
            }
        }
        index += 1;
    }
}

fn procedural_block_start(token: &Token, at_statement_start: bool, parentheses: usize) -> bool {
    at_statement_start
        && parentheses == 0
        && matches!(token, Token::Word(word) if word.quote_style.is_none()
            && ["begin", "if", "loop"].iter().any(|name| word.value.eq_ignore_ascii_case(name)))
}

fn declaration_start(parser: &Parser<'_>, index: usize) -> bool {
    let mut index = next(parser, index);
    if keyword(&parser.token_at(index).token, Keyword::OR) {
        index = next(parser, index);
        if !keyword(&parser.token_at(index).token, Keyword::REPLACE) {
            return false;
        }
        index = next(parser, index);
    }
    [Keyword::FUNCTION, Keyword::PROCEDURE]
        .iter()
        .any(|value| keyword(&parser.token_at(index).token, *value))
}

fn next(parser: &Parser<'_>, index: usize) -> usize {
    let mut index = index + 1;
    while matches!(parser.token_at(index).token, Token::Whitespace(_)) {
        index += 1;
    }
    index
}

fn child_boundary(parser: &Parser<'_>, index: usize) -> bool {
    let before = previous(parser, index);
    parser.token_at(before).token == Token::SemiColon
        || keyword(&parser.token_at(before).token, Keyword::ATOMIC)
            && keyword(
                &parser.token_at(previous(parser, before)).token,
                Keyword::BEGIN,
            )
}

fn label(parser: &Parser<'_>, index: usize) -> bool {
    let token = parser.token_at(previous(parser, index));
    // ColLabel accepts reserved keywords after AS and qualified field access.
    token.token == Token::Period || keyword(&token.token, Keyword::AS)
}

fn previous(parser: &Parser<'_>, index: usize) -> usize {
    let mut index = index.saturating_sub(1);
    while index > 0 && matches!(parser.token_at(index).token, Token::Whitespace(_)) {
        index -= 1;
    }
    index
}
