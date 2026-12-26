//! PostgreSQL ALTER forms that sqlparser does not recognize.
use sqlparser::{
    ast::{DiscardObject, Statement},
    keywords::Keyword,
    parser::{Parser, ParserError},
    tokenizer::Token,
};

mod domain;
mod materialized_view;
mod sequence;
mod type_;

pub(super) fn parse(parser: &mut Parser<'_>) -> Option<Result<Statement, ParserError>> {
    if !parser.peek_keyword(Keyword::ALTER) {
        return None;
    }
    if matches!(&parser.peek_nth_token_ref(1).token, Token::Word(w) if w.keyword == Keyword::TYPE) {
        parser.next_token();
        parser.next_token();
        return Some(type_::parse(parser).map(|()| marker()));
    }
    let parse = |p: &mut Parser<'_>| {
        p.next_token();
        match p.expect_one_of_keywords(&[
            Keyword::DOMAIN,
            Keyword::SEQUENCE,
            Keyword::MATERIALIZED,
        ])? {
            Keyword::DOMAIN => domain::parse(p)?,
            Keyword::SEQUENCE => sequence::parse(p)?,
            _ => {
                p.expect_keyword_is(Keyword::VIEW)?;
                materialized_view::parse(p)?;
            }
        }
        if !matches!(p.peek_token_ref().token, Token::EOF | Token::SemiColon) {
            return p.expected("end of ALTER statement", p.peek_token());
        }
        Ok(marker())
    };
    parser.maybe_parse(parse).transpose()
}

pub(super) fn marker() -> Statement {
    Statement::Discard {
        object_type: DiscardObject::PLANS,
    }
}

pub(super) fn name(parser: &mut Parser<'_>) -> Result<(), ParserError> {
    parser.parse_object_name(false).map(|_| ())
}

pub(super) fn cascade_or_restrict(parser: &mut Parser<'_>) {
    if parser.parse_keyword(Keyword::CASCADE) {
        return;
    }
    let _ = parser.parse_keyword(Keyword::RESTRICT);
}
pub(super) fn number(p: &mut Parser<'_>) -> Result<(), ParserError> {
    if !p.consume_token(&Token::Minus) {
        let _ = p.consume_token(&Token::Plus);
    }
    if !matches!(p.peek_token_ref().token, Token::Number(..)) {
        return p.expected("numeric literal", p.peek_token());
    }
    p.next_token();
    Ok(())
}
