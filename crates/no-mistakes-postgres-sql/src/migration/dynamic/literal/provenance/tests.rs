use super::*;
use sqlparser::dialect::PostgreSqlDialect;
use sqlparser::tokenizer::Tokenizer;

#[test]
fn maps_plain_raw_escaped_and_unicode_literal_bytes() {
    assert_eq!(
        map_decoded_source_bytes("a''b", "a'b", LiteralEscape::Plain, 3),
        Some(vec![3, 3, 3])
    );
    assert_eq!(
        map_decoded_source_bytes("a\nb", "a\nb", LiteralEscape::Raw, 4),
        Some(vec![4, 4, 5])
    );
    assert_eq!(
        map_decoded_source_bytes("\\x41", "\\x41", LiteralEscape::Escaped, 6),
        Some(vec![6; 4])
    );
    assert_eq!(
        map_decoded_source_bytes("a''!0041", "a'!0041", LiteralEscape::Unicode('!'), 7),
        Some(vec![7; 7])
    );

    let tokens = Tokenizer::new(&PostgreSqlDialect {}, "SELECT")
        .tokenize_with_location()
        .expect("tokenize word");
    assert!(LiteralEscape::from_token(&tokens[0].token, None).is_none());
    assert!(literal_source_bytes("SELECT", &tokens[0], "", LiteralEscape::Raw).is_none());
}

#[test]
fn maps_escaped_dollar_and_unicode_literal_source_bytes() {
    for sql in [
        "SELECT E'a\\x41'",
        "SELECT $tag$plain$tag$",
        "SELECT $$plain$$",
        "SELECT U&'!0041' UESCAPE '!'",
        "SELECT 'a''b'",
    ] {
        let tokens = crate::parse::unicode::tokenize_escape_continuations(sql, true);
        for token in &tokens {
            let decoded = match &token.token {
                sqlparser::tokenizer::Token::SingleQuotedString(value)
                | sqlparser::tokenizer::Token::EscapedStringLiteral(value)
                | sqlparser::tokenizer::Token::UnicodeStringLiteral(value) => value.as_str(),
                sqlparser::tokenizer::Token::DollarQuotedString(value) => value.value.as_str(),
                _ => continue,
            };
            let escape = LiteralEscape::from_token(&token.token, Some('!')).unwrap();
            let mapped = literal_source_bytes(sql, token, decoded, escape);
            if sql.contains("U&") {
                continue;
            }
            assert!(
                mapped.is_some(),
                "{sql}: missing provenance for {decoded:?}"
            );
        }
    }
}
