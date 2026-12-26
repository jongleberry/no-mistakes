use super::cascade_or_restrict;
use sqlparser::{
    keywords::Keyword,
    parser::{Parser, ParserError},
    tokenizer::Token,
};

pub(super) fn parse(parser: &mut Parser<'_>) -> Result<(), ParserError> {
    super::name(parser)?;
    let composite = attribute_action(parser);
    parse_action(parser)?;
    while composite && parser.consume_token(&Token::Comma) {
        if !attribute_action(parser) {
            return parser.expected("composite attribute action", parser.peek_token());
        }
        parse_action(parser)?;
    }
    Ok(())
}

fn parse_action(parser: &mut Parser<'_>) -> Result<(), ParserError> {
    if parser.parse_keywords(&[Keyword::OWNER, Keyword::TO]) {
        parser.parse_owner()?;
    } else if parser.parse_keywords(&[Keyword::SET, Keyword::SCHEMA]) {
        super::name(parser)?;
    } else if parser.parse_keyword(Keyword::SET) {
        parser.expect_token(&Token::LParen)?;
        parser.parse_comma_separated(|parser| {
            parser.parse_identifier()?;
            parser.expect_token(&Token::Eq)?;
            parser.parse_expr().map(|_| ())
        })?;
        parser.expect_token(&Token::RParen)?;
    } else if parser.parse_keyword(Keyword::RENAME) {
        rename(parser)?;
    } else if parser.parse_keywords(&[Keyword::ADD, Keyword::VALUE]) {
        let _ = parser.parse_keywords(&[Keyword::IF, Keyword::NOT, Keyword::EXISTS]);
        enum_label(parser)?;
        if parser.parse_keyword(Keyword::BEFORE) || parser.parse_keyword(Keyword::AFTER) {
            enum_label(parser)?;
        }
    } else if parser.parse_keyword(Keyword::ADD) {
        expect_attribute(parser)?;
        attribute(parser)?;
        cascade_or_restrict(parser);
    } else if parser.parse_keyword(Keyword::DROP) {
        expect_attribute(parser)?;
        let _ = parser.parse_keywords(&[Keyword::IF, Keyword::EXISTS]);
        parser.parse_identifier()?;
        cascade_or_restrict(parser);
    } else if parser.parse_keyword(Keyword::ALTER) {
        alter_attribute(parser)?;
    } else {
        return Err(ParserError::ParserError(
            "unsupported ALTER TYPE action".into(),
        ));
    }
    Ok(())
}

fn attribute(parser: &mut Parser<'_>) -> Result<(), ParserError> {
    parser.parse_identifier()?;
    parser.parse_data_type()?;
    if parser.parse_keyword(Keyword::COLLATE) {
        super::name(parser)?;
    }
    Ok(())
}

fn expect_attribute(parser: &mut Parser<'_>) -> Result<(), ParserError> {
    if matches!(&parser.peek_token().token, Token::Word(word) if word.quote_style.is_none() && word.value.eq_ignore_ascii_case("ATTRIBUTE"))
    {
        parser.next_token();
        Ok(())
    } else {
        parser.expected("ATTRIBUTE", parser.peek_token())
    }
}

fn enum_label(parser: &mut Parser<'_>) -> Result<(), ParserError> {
    if matches!(
        parser.peek_token_ref().token,
        Token::SingleQuotedString(_)
            | Token::DollarQuotedString(_)
            | Token::EscapedStringLiteral(_)
            | Token::UnicodeStringLiteral(_)
    ) {
        parser.next_token();
        Ok(())
    } else {
        parser.expected("quoted enum label", parser.peek_token())
    }
}
fn rename(parser: &mut Parser<'_>) -> Result<(), ParserError> {
    if parser.parse_keyword(Keyword::TO) {
        parser.parse_identifier()?;
    } else if parser.parse_keyword(Keyword::VALUE) {
        enum_label(parser)?;
        parser.expect_keyword(Keyword::TO)?;
        enum_label(parser)?;
    } else {
        expect_attribute(parser)?;
        parser.parse_identifier()?;
        parser.expect_keyword(Keyword::TO)?;
        parser.parse_identifier()?;
        cascade_or_restrict(parser);
    }
    Ok(())
}
fn alter_attribute(parser: &mut Parser<'_>) -> Result<(), ParserError> {
    expect_attribute(parser)?;
    parser.parse_identifier()?;
    let _ = parser.parse_keywords(&[Keyword::SET, Keyword::DATA]);
    parser.expect_keyword_is(Keyword::TYPE)?;
    parser.parse_data_type()?;
    if parser.parse_keyword(Keyword::COLLATE) {
        super::name(parser)?;
    }
    cascade_or_restrict(parser);
    Ok(())
}
fn attribute_action(p: &Parser<'_>) -> bool {
    matches!(&p.peek_token_ref().token, Token::Word(w) if matches!(w.keyword, Keyword::ADD | Keyword::DROP | Keyword::ALTER))
        && matches!(&p.peek_nth_token_ref(1).token, Token::Word(w) if w.quote_style.is_none() && w.value.eq_ignore_ascii_case("ATTRIBUTE"))
}
