use crate::idents::ident_key;
use sqlparser::{
    dialect::PostgreSqlDialect,
    keywords::Keyword,
    parser::Parser,
    tokenizer::{Location, Token, TokenWithSpan},
};
// sqlparser's RETURNING AST stores just the item list. Associate the optional
// WITH header with its first item by source position, including inside CTEs.
pub(super) fn aliases(tokens: &[TokenWithSpan]) -> Option<(usize, Location, [String; 2])> {
    let mut parser = Parser::new(&PostgreSqlDialect {}).with_tokens_with_locations(
        tokens
            .iter()
            .filter(|token| !matches!(token.token, Token::Whitespace(_)))
            .take(12)
            .cloned()
            .collect(),
    );
    parser.expect_keyword(Keyword::WITH).ok()?;
    parser.expect_token(&Token::LParen).ok()?;
    let mut names = ["old".to_owned(), "new".to_owned()];
    let mut seen = [false; 2];
    loop {
        let index = match ident_key(&parser.parse_identifier().ok()?).as_str() {
            "old" => 0,
            "new" => 1,
            _ => return None,
        };
        if std::mem::replace(&mut seen[index], true) {
            return None;
        }
        parser.expect_keyword(Keyword::AS).ok()?;
        names[index] = ident_key(&parser.parse_identifier().ok()?);
        if !parser.consume_token(&Token::Comma) {
            break;
        }
    }
    parser.expect_token(&Token::RParen).ok()?;
    let location = parser.peek_token().span.start;
    Some((
        tokens.iter().position(|t| t.span.start == location)?,
        location,
        names,
    ))
}
