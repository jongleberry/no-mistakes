use super::*;
use sqlparser::dialect::PostgreSqlDialect;

/// Bare END is a PostgreSQL query label, even where the native parser rejects
/// it. Continuing query tokens preserve that child's full atomic ownership.
pub(super) fn continues_query(parser: &Parser<'_>, child_start: usize, index: usize) -> bool {
    if child_boundary(parser, index) {
        return false;
    }
    match &parser.token_at(next(parser, index)).token {
        Token::SemiColon => parses_terminal_alias(parser, child_start, index),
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

fn parses_terminal_alias(parser: &Parser<'_>, child_start: usize, end: usize) -> bool {
    let mut tokens: Vec<_> = (child_start..end)
        .map(|index| parser.token_at(index).clone())
        .collect();
    let mut alias = parser.token_at(end).clone();
    alias.token = Token::make_word("end", Some('"'));
    tokens.push(alias);
    let mut child = Parser::new(&PostgreSqlDialect {}).with_tokens_with_locations(tokens);
    child.parse_statement().is_ok() && child.peek_token().token == Token::EOF
}
