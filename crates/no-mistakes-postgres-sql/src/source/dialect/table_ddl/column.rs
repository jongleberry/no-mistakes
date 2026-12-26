use super::{storage, word, Parser, ParserError, Token, K};
use sqlparser::ast::{AlterColumnOperation, AlterTableOperation};

pub(super) fn collated_type(parser: &mut Parser<'_>) -> Result<AlterTableOperation, ParserError> {
    parser.expect_keyword(K::ALTER)?;
    let _ = parser.parse_keyword(K::COLUMN);
    let column_name = parser.parse_identifier()?;
    let had_set = parser.parse_keywords(&[K::SET, K::DATA]);
    parser.expect_keyword(K::TYPE)?;
    let data_type = parser.parse_data_type()?;
    parser.expect_keyword(K::COLLATE)?;
    parser.parse_object_name(false)?;
    let using = if parser.parse_keyword(K::USING) {
        Some(parser.parse_expr()?)
    } else {
        None
    };
    Ok(AlterTableOperation::AlterColumn {
        column_name,
        op: AlterColumnOperation::SetDataType {
            data_type,
            using,
            had_set,
        },
    })
}

pub(super) fn action(parser: &mut Parser<'_>) -> Result<(), ParserError> {
    if parser.parse_keyword(K::DROP) {
        if !word(parser, "EXPRESSION") {
            parser.expect_keyword(K::IDENTITY)?;
        }
        let _ = parser.parse_keywords(&[K::IF, K::EXISTS]);
    } else if parser.parse_keyword(K::RESET) {
        parser.parse_parenthesized(|p| p.parse_comma_separated(|p| p.parse_identifier()))?;
    } else if parser.peek_keyword(K::RESTART) {
        identity(parser)?;
    } else {
        parser.expect_keyword(K::SET)?;
        if word(parser, "EXPRESSION") {
            parser.expect_keyword(K::AS)?;
            parser.parse_parenthesized(|p| p.parse_expr())?;
        } else if parser.parse_keyword(K::STATISTICS) {
            if !parser.parse_keyword(K::DEFAULT) {
                integer(parser)?;
            }
        } else if parser.parse_keyword(K::STORAGE) {
            storage(parser)?;
        } else if parser.parse_keyword(K::COMPRESSION) {
            parser.parse_identifier()?;
        } else if parser.peek_token_ref().token == Token::LParen {
            parser.parse_parenthesized(|p| {
                p.parse_comma_separated(|p| {
                    p.parse_identifier()?;
                    p.expect_token(&Token::Eq)?;
                    p.parse_expr()
                })
            })?;
        } else {
            parser.prev_token();
            identity(parser)?;
        }
    }
    Ok(())
}

pub(super) fn integer(parser: &mut Parser<'_>) -> Result<(), ParserError> {
    if !parser.consume_token(&Token::Minus) {
        let _ = parser.consume_token(&Token::Plus);
    }
    parser.parse_literal_uint()?;
    Ok(())
}

fn identity(parser: &mut Parser<'_>) -> Result<(), ParserError> {
    loop {
        if parser.parse_keyword(K::RESTART) {
            if parser.parse_keyword(K::WITH)
                || matches!(
                    parser.peek_token_ref().token,
                    Token::Number(..) | Token::Plus | Token::Minus
                )
            {
                integer(parser)?;
            }
        } else {
            parser.expect_keyword(K::SET)?;
            if parser.parse_keyword(K::GENERATED) {
                if !parser.parse_keyword(K::ALWAYS) {
                    parser.expect_keywords(&[K::BY, K::DEFAULT])?;
                }
            } else if parser.parse_keyword(K::NO) {
                parser.expect_one_of_keywords(&[K::MAXVALUE, K::MINVALUE, K::CYCLE])?;
            } else if !parser.parse_keyword(K::CYCLE) {
                match parser.expect_one_of_keywords(&[
                    K::INCREMENT,
                    K::START,
                    K::MINVALUE,
                    K::MAXVALUE,
                    K::CACHE,
                ])? {
                    K::INCREMENT => {
                        let _ = parser.parse_keyword(K::BY);
                    }
                    K::START => {
                        let _ = parser.parse_keyword(K::WITH);
                    }
                    _ => {}
                }
                integer(parser)?;
            }
        }
        if !parser.peek_keyword(K::RESTART) && !parser.peek_keyword(K::SET) {
            return Ok(());
        }
    }
}
