use super::{child_boundary, next, Keyword, Parser, Token};
use sqlparser::{dialect::PostgreSqlDialect, parser::ParserError};

/// Bare END is a PostgreSQL query label, even where the native parser rejects
/// it. Continuing query tokens preserve that child's full atomic ownership.
pub(super) fn continues_query(
    parser: &Parser<'_>,
    child_start: usize,
    index: usize,
    aliases: &[usize],
    balanced: bool,
) -> bool {
    if child_boundary(parser, index) {
        return false;
    }
    match &parser.token_at(next(parser, index)).token {
        Token::SemiColon => parses_terminal_alias(parser, child_start, index, aliases, balanced),
        Token::Comma | Token::RParen => true,
        Token::Word(word) if word.quote_style.is_none() => [
            Keyword::FROM,
            Keyword::INTO,
            Keyword::WHERE,
            Keyword::GROUP,
            Keyword::HAVING,
            Keyword::WINDOW,
            Keyword::ORDER,
            Keyword::LIMIT,
            Keyword::OFFSET,
            Keyword::FETCH,
            Keyword::UNION,
            Keyword::INTERSECT,
            Keyword::EXCEPT,
            Keyword::FOR,
            Keyword::JOIN,
            Keyword::INNER,
            Keyword::LEFT,
            Keyword::RIGHT,
            Keyword::FULL,
            Keyword::CROSS,
            Keyword::ON,
            Keyword::USING,
        ]
        .contains(&word.keyword),
        _ => false,
    }
}

fn parses_terminal_alias(
    parser: &Parser<'_>,
    child_start: usize,
    end: usize,
    aliases: &[usize],
    balanced: bool,
) -> bool {
    let tokens = (child_start..=end)
        .map(|index| {
            let mut token = parser.token_at(index).clone();
            if index == end || aliases.binary_search(&index).is_ok() {
                token.token = Token::make_word("end", Some('"'));
            }
            token
        })
        .collect();
    let mut child = Parser::new(&PostgreSqlDialect {}).with_tokens_with_locations(tokens);
    match child.parse_statement() {
        Ok(_) => child.peek_token().token == Token::EOF,
        Err(ParserError::RecursionLimitExceeded) => balanced,
        Err(_) => false,
    }
}
