use super::chunks::{
    has_non_ws, last_statement_terminator, located_chunks, split_statement_tokens,
};
use super::{keyword_of, skip_balanced_parens};
use sqlparser::dialect::PostgreSqlDialect;
use sqlparser::keywords::Keyword;
use sqlparser::parser::Parser;
use sqlparser::tokenizer::{Location, Token, Tokenizer, Word};

fn word(keyword: Keyword, value: &str) -> Token {
    Token::Word(Word {
        value: value.to_string(),
        quote_style: None,
        keyword,
    })
}

#[test]
fn helpers_cover_non_keyword_and_empty_splits() {
    assert!(keyword_of(&Token::SemiColon).is_none());
    assert!(!has_non_ws(&[Token::Whitespace(
        sqlparser::tokenizer::Whitespace::Space
    )]));
    assert!(split_statement_tokens(vec![
        Token::SemiColon,
        Token::Whitespace(sqlparser::tokenizer::Whitespace::Space),
        Token::SemiColon,
    ])
    .is_empty());
    assert_eq!(
        skip_balanced_parens(
            &[Token::LParen, word(Keyword::NoKeyword, "id"), Token::RParen],
            0
        ),
        Some(3)
    );
    assert!(skip_balanced_parens(&[Token::LParen], 0).is_none());
}

#[test]
fn statement_boundaries_keep_atomic_rules_and_later_dml() {
    let sql = include_str!(
        "../../../../../fixtures/postgres-facts/source/lenient-statement-boundaries.sql"
    );
    let tokens = Tokenizer::new(&PostgreSqlDialect {}, sql)
        .tokenize_with_location()
        .unwrap();
    let chunks: Vec<_> = located_chunks(&tokens).collect();
    let starts: Vec<_> = chunks
        .iter()
        .map(|chunk| {
            chunk
                .iter()
                .find(|token| !matches!(token.token, Token::Whitespace(_)))
                .unwrap()
                .span
                .start
                .line
        })
        .collect();
    assert_eq!(starts, [1, 7, 11, 12, 13]);
    assert_eq!(
        last_statement_terminator(&tokens, Some(Location::new(6, 1))),
        None
    );
    assert_eq!(
        last_statement_terminator(&tokens, Some(Location::new(10, 1))),
        Some(Location::new(6, 4))
    );

    let mut update = chunks[3].to_vec();
    super::query_compat::rewrite(&mut update);
    let mut parser = Parser::new(&PostgreSqlDialect {}).with_tokens_with_locations(update);
    let statement = parser.parse_statement().unwrap();
    assert_eq!(statement.to_string(), "UPDATE parcels SET slots = 5");
    assert_eq!(parser.peek_token().token, Token::EOF);
}
