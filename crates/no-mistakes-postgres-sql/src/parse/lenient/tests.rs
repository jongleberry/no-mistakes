use super::chunks::{has_non_ws, split_statement_tokens};
use super::{keyword_of, skip_balanced_parens};
use sqlparser::keywords::Keyword;
use sqlparser::tokenizer::{Token, Word};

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
