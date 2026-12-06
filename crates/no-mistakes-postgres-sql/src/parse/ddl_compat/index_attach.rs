use super::expect_end;
use sqlparser::ast::ObjectName;
use sqlparser::dialect::PostgreSqlDialect;
use sqlparser::keywords::Keyword;
use sqlparser::parser::Parser;
use sqlparser::tokenizer::TokenWithSpan;

pub(crate) fn parse(tokens: &[TokenWithSpan]) -> Option<(ObjectName, ObjectName, bool)> {
    let mut parser = Parser::new(&PostgreSqlDialect {}).with_tokens_with_locations(tokens.to_vec());
    parser
        .expect_keywords(&[Keyword::ALTER, Keyword::INDEX])
        .ok()?;
    let if_exists = parser.parse_keywords(&[Keyword::IF, Keyword::EXISTS]);
    let parent = parser.parse_object_name(false).ok()?;
    parser
        .expect_keywords(&[Keyword::ATTACH, Keyword::PARTITION])
        .ok()?;
    let partition = parser.parse_object_name(false).ok()?;
    let _ = parser.consume_token(&sqlparser::tokenizer::Token::SemiColon);
    expect_end(&mut parser).ok()?;
    Some((parent, partition, if_exists))
}
