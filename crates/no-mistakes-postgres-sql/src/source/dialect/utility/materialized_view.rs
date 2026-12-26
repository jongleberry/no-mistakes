use sqlparser::{
    keywords::Keyword,
    parser::{Parser, ParserError},
    tokenizer::Token,
};

pub(super) fn parse(parser: &mut Parser<'_>) -> Result<(), ParserError> {
    if parser.parse_keyword(Keyword::ALL) {
        parser.expect_keywords(&[Keyword::IN, Keyword::TABLESPACE])?;
        super::name(parser)?;
        if parser.parse_keywords(&[Keyword::OWNED, Keyword::BY]) {
            parser.parse_comma_separated(|parser| parser.parse_identifier())?;
        }
        parser.expect_keywords(&[Keyword::SET, Keyword::TABLESPACE])?;
        super::name(parser)?;
        let _ = parser.parse_keyword(Keyword::NOWAIT);
        return Ok(());
    }
    let _ = parser.parse_keywords(&[Keyword::IF, Keyword::EXISTS]);
    super::name(parser)?;
    let single = standalone(parser);
    parse_action(parser)?;
    while !single && parser.consume_token(&Token::Comma) {
        if standalone(parser) {
            return parser.expected("repeatable materialized view action", parser.peek_token());
        }
        parse_action(parser)?;
    }
    Ok(())
}

fn parse_action(parser: &mut Parser<'_>) -> Result<(), ParserError> {
    if parser.parse_keywords(&[Keyword::NO, Keyword::DEPENDS]) {
        parser.expect_keywords(&[Keyword::ON, Keyword::EXTENSION])?;
        return super::name(parser);
    }
    if parser.parse_keywords(&[Keyword::DEPENDS, Keyword::ON, Keyword::EXTENSION]) {
        return super::name(parser);
    }
    if parser.parse_keywords(&[Keyword::SET, Keyword::WITHOUT, Keyword::CLUSTER]) {
        return Ok(());
    }
    if parser.parse_keywords(&[Keyword::CLUSTER, Keyword::ON])
        || parser.parse_keywords(&[Keyword::SET, Keyword::ACCESS, Keyword::METHOD])
        || parser.parse_keywords(&[Keyword::SET, Keyword::TABLESPACE])
    {
        super::name(parser)?;
    } else if parser.parse_keywords(&[Keyword::OWNER, Keyword::TO]) {
        parser.parse_owner()?;
    } else if parser.parse_keywords(&[Keyword::SET, Keyword::SCHEMA]) {
        super::name(parser)?;
    } else if parser.parse_keywords(&[Keyword::RENAME, Keyword::TO]) {
        parser.parse_identifier()?;
    } else if parser.parse_keyword(Keyword::RENAME) {
        let _ = parser.parse_keyword(Keyword::COLUMN);
        parser.parse_identifier()?;
        parser.expect_keyword(Keyword::TO)?;
        parser.parse_identifier()?;
    } else if parser.parse_keyword(Keyword::ALTER) {
        alter_column(parser)?;
    } else if parser.parse_keyword(Keyword::SET) {
        parse_options(parser)?;
    } else if parser.parse_keyword(Keyword::RESET) {
        parse_names(parser)?;
    } else {
        return Err(ParserError::ParserError(
            "unsupported ALTER MATERIALIZED VIEW action".into(),
        ));
    }
    Ok(())
}

fn parse_options(parser: &mut Parser<'_>) -> Result<(), ParserError> {
    parser.expect_token(&Token::LParen)?;
    parser.parse_comma_separated(|parser| {
        parser.parse_identifier()?;
        parser.expect_token(&Token::Eq)?;
        parser.parse_expr().map(|_| ())
    })?;
    parser.expect_token(&Token::RParen).map(|_| ())
}

fn parse_names(parser: &mut Parser<'_>) -> Result<(), ParserError> {
    parser.expect_token(&Token::LParen)?;
    parser.parse_comma_separated(|parser| parser.parse_identifier())?;
    parser.expect_token(&Token::RParen).map(|_| ())
}
fn alter_column(parser: &mut Parser<'_>) -> Result<(), ParserError> {
    let _ = parser.parse_keyword(Keyword::COLUMN);
    parser.parse_identifier()?;
    if parser.parse_keywords(&[Keyword::SET, Keyword::STATISTICS]) {
        super::number(parser)?;
    } else if parser.parse_keywords(&[Keyword::SET, Keyword::STORAGE]) {
        if !parser.parse_keyword(Keyword::DEFAULT) {
            parser.parse_identifier()?;
        }
    } else if parser.parse_keywords(&[Keyword::SET, Keyword::COMPRESSION]) {
        super::name(parser)?;
    } else if parser.parse_keyword(Keyword::SET) {
        parse_options(parser)?;
    } else if parser.parse_keyword(Keyword::RESET) {
        parse_names(parser)?;
    } else {
        return Err(ParserError::ParserError(
            "expected SET STATISTICS, SET STORAGE, SET, or RESET after ALTER COLUMN".into(),
        ));
    }
    Ok(())
}
fn standalone(p: &Parser<'_>) -> bool {
    matches!(&p.peek_token_ref().token, Token::Word(w) if matches!(w.keyword, Keyword::NO | Keyword::DEPENDS | Keyword::RENAME))
        || (p.peek_keyword(Keyword::SET)
            && matches!(&p.peek_nth_token_ref(1).token, Token::Word(w) if w.keyword == Keyword::SCHEMA))
}
