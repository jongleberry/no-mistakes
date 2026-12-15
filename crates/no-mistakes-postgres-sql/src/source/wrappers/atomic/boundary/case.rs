use super::{keyword, label, next, previous, Keyword, Parser, Token};

pub(super) fn is_expression(parser: &Parser<'_>, index: usize) -> bool {
    if label(parser, index) {
        return false;
    }
    if case_function(parser, index) {
        return true;
    }
    // A bare CASE label can end a projection. A CASE expression always has a
    // condition or WHEN next, never one of these projection/statement boundaries.
    match &parser.token_at(next(parser, index)).token {
        Token::SemiColon | Token::Comma | Token::RParen | Token::EOF => false,
        Token::Word(word) => ![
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
        _ => true,
    }
}

fn case_function(parser: &Parser<'_>, index: usize) -> bool {
    let function = next(parser, index);
    if ![
        Keyword::LEFT,
        Keyword::RIGHT,
        Keyword::INNER,
        Keyword::FULL,
        Keyword::CROSS,
        Keyword::JOIN,
    ]
    .iter()
    .any(|value| keyword(&parser.token_at(function).token, *value))
        || parser.token_at(next(parser, function)).token != Token::LParen
    {
        return false;
    }
    let previous = parser.token_at(previous(parser, index));
    // A word/closed table factor before CASE makes it a bare alias, as in
    // FROM target CASE JOIN (SELECT ...), rather than a new CASE expression.
    match &previous.token {
        Token::Word(word) => {
            word.quote_style.is_none()
                && [
                    Keyword::SELECT,
                    Keyword::CASE,
                    Keyword::THEN,
                    Keyword::ELSE,
                    Keyword::WHEN,
                    Keyword::WHERE,
                    Keyword::HAVING,
                    Keyword::RETURNING,
                    Keyword::ON,
                    Keyword::BY,
                    Keyword::AND,
                    Keyword::OR,
                    Keyword::NOT,
                    Keyword::DISTINCT,
                    Keyword::ALL,
                    Keyword::BETWEEN,
                    Keyword::SYMMETRIC,
                    Keyword::ASYMMETRIC,
                    Keyword::VARIADIC,
                    Keyword::FROM,
                    Keyword::ZONE,
                    Keyword::LIMIT,
                    Keyword::OFFSET,
                    Keyword::DEFAULT,
                    Keyword::RETURN,
                    Keyword::IN,
                    Keyword::BOTH,
                    Keyword::LEADING,
                    Keyword::TRAILING,
                    Keyword::PLACING,
                    Keyword::SIMILAR,
                    Keyword::TO,
                    Keyword::LIKE,
                    Keyword::ILIKE,
                    Keyword::ESCAPE,
                    Keyword::FIRST,
                    Keyword::NEXT,
                ]
                .contains(&word.keyword)
        }
        _ => previous.token != Token::RParen,
    }
}
