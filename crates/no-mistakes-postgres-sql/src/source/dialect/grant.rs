//! PostgreSQL GRANT targets and column privileges missing from sqlparser.
use sqlparser::ast::{DiscardObject, Statement};
use sqlparser::keywords::Keyword::{
    ALL, ALTER, BY, CREATE, DATA, DOMAIN, FOREIGN, GRANT, GRANTED, GROUP, LANGUAGE, LARGE, OBJECT,
    ON, OPTION, PARAMETER, PRIVILEGES, SELECT, SERVER, SET, SYSTEM, TABLE, TABLESPACE, TO, TYPE,
    UPDATE, USAGE, WITH, WRAPPER,
};
use sqlparser::parser::{Parser, ParserError};
use sqlparser::tokenizer::Token;

pub(super) fn parse(parser: &mut Parser<'_>) -> Option<Result<Statement, ParserError>> {
    if !parser.peek_keyword(GRANT) {
        return None;
    }
    // Leave native grants (including role membership) to sqlparser. Commit only
    // after recognizing an unsupported privilege/target pair.
    match parser.maybe_parse(header) {
        Ok(None) => None,
        Ok(Some(())) => Some(recipients(parser)),
        Err(error) => Some(Err(error)),
    }
}

fn header(parser: &mut Parser<'_>) -> Result<(), ParserError> {
    parser.expect_keyword_is(GRANT)?;
    match parser.expect_one_of_keywords(&[ALL, SET, ALTER, SELECT, UPDATE, USAGE, CREATE])? {
        ALL => {
            let _ = parser.parse_keyword(PRIVILEGES);
            if !parser.consume_token(&Token::LParen) {
                parser.expect_keyword_is(ON)?;
                return additional_targets(parser);
            }
            parser.parse_comma_separated(identifier)?;
            parser.expect_token(&Token::RParen)?;
            parser.expect_keyword_is(ON)?;
            let _ = parser.parse_keyword(TABLE);
            qualified_names(parser)
        }
        SET | ALTER => {
            parser.prev_token();
            parser.parse_comma_separated(|parser| {
                if !parser.parse_keyword(SET) {
                    parser.expect_keywords(&[ALTER, SYSTEM])?;
                }
                Ok(())
            })?;
            parser.expect_keywords(&[ON, PARAMETER])?;
            qualified_names(parser)
        }
        SELECT | UPDATE => {
            while parser.consume_token(&Token::Comma) {
                parser.expect_one_of_keywords(&[SELECT, UPDATE])?;
            }
            parser.expect_keywords(&[ON, LARGE, OBJECT])?;
            parser.parse_comma_separated(Parser::parse_literal_uint)?;
            Ok(())
        }
        CREATE => {
            parser.expect_keywords(&[ON, TABLESPACE])?;
            parser.parse_comma_separated(identifier)?;
            Ok(())
        }
        _ => {
            parser.expect_keyword_is(ON)?;
            usage_targets(parser)
        }
    }
}

fn additional_targets(parser: &mut Parser<'_>) -> Result<(), ParserError> {
    if parser.parse_keywords(&[LARGE, OBJECT]) {
        parser.parse_comma_separated(Parser::parse_literal_uint)?;
    } else if parser.parse_keyword(PARAMETER) {
        qualified_names(parser)?;
    } else if parser.parse_keyword(TABLESPACE) {
        parser.parse_comma_separated(identifier)?;
    } else {
        usage_targets(parser)?;
    }
    Ok(())
}

fn usage_targets(parser: &mut Parser<'_>) -> Result<(), ParserError> {
    match parser.expect_one_of_keywords(&[FOREIGN, LANGUAGE, DOMAIN, TYPE])? {
        FOREIGN => {
            if !parser.parse_keyword(SERVER) {
                parser.expect_keywords(&[DATA, WRAPPER])?;
            }
        }
        DOMAIN | TYPE => return qualified_names(parser),
        _ => {}
    }
    parser.parse_comma_separated(identifier)?;
    Ok(())
}

fn identifier(parser: &mut Parser<'_>) -> Result<(), ParserError> {
    if !crate::parse::col_id(&parser.peek_token_ref().token) {
        return parser.expected_ref("PostgreSQL identifier", parser.peek_token_ref());
    }
    parser.parse_identifier().map(|_| ())
}

fn qualified_part(parser: &mut Parser<'_>) -> Result<(), ParserError> {
    if !crate::parse::attribute(&parser.peek_token_ref().token) {
        return parser.expected_ref("PostgreSQL identifier", parser.peek_token_ref());
    }
    parser.parse_identifier().map(|_| ())
}

fn qualified_names(parser: &mut Parser<'_>) -> Result<(), ParserError> {
    parser.parse_comma_separated(|parser| {
        identifier(parser)?;
        while parser.consume_token(&Token::Period) {
            qualified_part(parser)?;
        }
        Ok(())
    })?;
    Ok(())
}

fn role(parser: &mut Parser<'_>) -> Result<(), ParserError> {
    let _ = parser.parse_keyword(GROUP);
    role_spec(parser)
}

fn role_spec(parser: &mut Parser<'_>) -> Result<(), ParserError> {
    use sqlparser::keywords::Keyword::{CURRENT_ROLE, CURRENT_USER, SESSION_USER};
    if parser
        .parse_one_of_keywords(&[CURRENT_ROLE, CURRENT_USER, SESSION_USER])
        .is_some()
    {
        return Ok(());
    }
    identifier(parser)
}

fn recipients(parser: &mut Parser<'_>) -> Result<Statement, ParserError> {
    parser.expect_keyword_is(TO)?;
    parser.parse_comma_separated(role)?;
    if parser.parse_keyword(WITH) {
        parser.expect_keywords(&[GRANT, OPTION])?;
    }
    if parser.parse_keyword(GRANTED) {
        parser.expect_keyword_is(BY)?;
        role_spec(parser)?;
    }
    // Match ddl_compat's neutral metadata marker. The source retains the GRANT text.
    Ok(Statement::Discard {
        object_type: DiscardObject::PLANS,
    })
}
