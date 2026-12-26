use super::cascade_or_restrict;
use sqlparser::{
    keywords::Keyword,
    parser::{Parser, ParserError},
    tokenizer::Token,
};

pub(super) fn parse(parser: &mut Parser<'_>) -> Result<(), ParserError> {
    super::name(parser)?;
    if parser.parse_keywords(&[Keyword::OWNER, Keyword::TO]) {
        parser.parse_owner()?;
    } else if parser.parse_keywords(&[Keyword::SET, Keyword::SCHEMA]) {
        super::name(parser)?;
    } else if parser.parse_keywords(&[Keyword::RENAME, Keyword::CONSTRAINT]) {
        parser.parse_identifier()?;
        parser.expect_keyword(Keyword::TO)?;
        parser.parse_identifier()?;
    } else if parser.parse_keywords(&[Keyword::RENAME, Keyword::TO]) {
        parser.parse_identifier()?;
    } else if parser.parse_keywords(&[Keyword::SET, Keyword::DEFAULT]) {
        parser.parse_expr()?;
    } else if parser.parse_keywords(&[Keyword::DROP, Keyword::DEFAULT])
        || parser.parse_keywords(&[Keyword::SET, Keyword::NOT, Keyword::NULL])
        || parser.parse_keywords(&[Keyword::DROP, Keyword::NOT, Keyword::NULL])
    {
        return Ok(());
    } else if parser.parse_keywords(&[Keyword::DROP, Keyword::CONSTRAINT]) {
        let _ = parser.parse_keywords(&[Keyword::IF, Keyword::EXISTS]);
        parser.parse_identifier()?;
        cascade_or_restrict(parser);
    } else if parser.parse_keywords(&[Keyword::VALIDATE, Keyword::CONSTRAINT]) {
        parser.parse_identifier()?;
    } else if parser.parse_keyword(Keyword::ADD) {
        add_constraint(parser)?;
    } else {
        return Err(ParserError::ParserError(
            "unsupported ALTER DOMAIN action".into(),
        ));
    }
    Ok(())
}
fn add_constraint(parser: &mut Parser<'_>) -> Result<(), ParserError> {
    if parser.parse_keyword(Keyword::CONSTRAINT) {
        parser.parse_identifier()?;
    }
    if parser.parse_keyword(Keyword::NOT) {
        parser.expect_keywords(&[Keyword::NULL])?;
    } else {
        parser.expect_keyword_is(Keyword::CHECK)?;
        parser.expect_token(&Token::LParen)?;
        parser.parse_expr()?;
        parser.expect_token(&Token::RParen)?;
        let _ = parser.parse_keywords(&[Keyword::NOT, Keyword::VALID]);
    }
    Ok(())
}
