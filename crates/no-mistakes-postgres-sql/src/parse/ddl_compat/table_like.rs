use sqlparser::dialect::PostgreSqlDialect;
use sqlparser::keywords::Keyword;
use sqlparser::parser::Parser;
use sqlparser::tokenizer::{Token, TokenWithSpan};

pub(super) fn rewrite(code: &[TokenWithSpan]) -> Option<Vec<TokenWithSpan>> {
    let mut parser = Parser::new(&PostgreSqlDialect {}).with_tokens_with_locations(code.to_vec());
    if !parser.parse_keyword(Keyword::CREATE) {
        return None;
    }
    let _ = parser.parse_one_of_keywords(&[Keyword::TEMP, Keyword::TEMPORARY, Keyword::UNLOGGED]);
    if !parser.parse_keyword(Keyword::TABLE) {
        return None;
    }
    let _ = parser.parse_keywords(&[Keyword::IF, Keyword::NOT, Keyword::EXISTS]);
    parser.parse_object_name(false).ok()?;
    if !parser.consume_token(&Token::LParen) || !parser.parse_keyword(Keyword::LIKE) {
        return None;
    }
    parser.parse_object_name(false).ok()?;
    let start = parser.peek_token().span.start;
    let mut options = 0;
    while parser
        .parse_one_of_keywords(&[Keyword::INCLUDING, Keyword::EXCLUDING])
        .is_some()
    {
        let option = parser.next_token();
        if ![
            "ALL",
            "COMMENTS",
            "COMPRESSION",
            "CONSTRAINTS",
            "DEFAULTS",
            "GENERATED",
            "IDENTITY",
            "INDEXES",
            "STATISTICS",
            "STORAGE",
        ]
        .iter()
        .any(|name| super::word(&option, name))
        {
            return None;
        }
        options += 1;
    }
    let end = parser.peek_token().span.start;
    if options == 0 || !parser.consume_token(&Token::RParen) {
        return None;
    }
    Some(
        code.iter()
            .filter(|token| token.span.start < start || token.span.start >= end)
            .cloned()
            .collect(),
    )
}
