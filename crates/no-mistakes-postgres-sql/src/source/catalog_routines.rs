use super::locations::Locations;
use sqlparser::{dialect::PostgreSqlDialect, keywords::Keyword, parser::Parser, tokenizer::Token};
use std::ops::Range;

pub fn catalog_atomic_close(source: &str) -> Option<usize> {
    let parser = Parser::new(&PostgreSqlDialect {})
        .try_with_sql(source)
        .ok()?;
    let token = parser.token_at(super::wrappers::catalog_atomic_end(&parser));
    if super::wrappers::keyword(&token.token, Keyword::END) {
        return Some(Locations::new(source).position(token.span.start)?.offset);
    }
    None
}

pub fn inline_return_keyword(after_parameters: &str) -> Option<Range<usize>> {
    option_keyword(after_parameters, Keyword::RETURN)
}

pub fn inline_language_keyword(after_parameters: &str) -> Option<usize> {
    option_keyword(after_parameters, Keyword::LANGUAGE).map(|keyword| keyword.end)
}

fn option_keyword(after_parameters: &str, target: Keyword) -> Option<Range<usize>> {
    let mut parser = Parser::new(&PostgreSqlDialect {})
        .try_with_sql(after_parameters)
        .ok()?;
    if parser.parse_keyword(Keyword::RETURNS) {
        let _ = parser.parse_keyword(Keyword::SETOF);
        parser.parse_data_type().ok()?;
    }
    let mut parentheses = 0usize;
    loop {
        let token = parser.next_token();
        match token.token {
            Token::LParen => parentheses += 1,
            Token::RParen => parentheses = parentheses.saturating_sub(1),
            Token::EOF => return None,
            Token::Word(word) if parentheses == 0 && word.quote_style.is_none() => {
                match word.keyword {
                    keyword if keyword == target => {
                        let span = Locations::new(after_parameters).span(token.span)?;
                        return Some(span.start.offset..span.end.offset);
                    }
                    Keyword::LANGUAGE => {
                        parser.next_token();
                    }
                    Keyword::SUPPORT => {
                        parser.parse_object_name(false).ok()?;
                    }
                    Keyword::SET => setting(&mut parser)?,
                    _ => {}
                }
            }
            _ => {}
        }
    }
}

fn setting(parser: &mut Parser<'_>) -> Option<()> {
    parser.parse_object_name(false).ok()?;
    if !parser.parse_keywords(&[Keyword::FROM, Keyword::CURRENT]) {
        if !parser.consume_token(&Token::Eq) && !parser.parse_keyword(Keyword::TO) {
            return None;
        }
        parser.parse_comma_separated(Parser::parse_expr).ok()?;
    }
    Some(())
}
