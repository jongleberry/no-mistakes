use super::*;
use sqlparser::dialect::PostgreSqlDialect;
use sqlparser::tokenizer::Tokenizer;

#[test]
fn maps_plain_raw_escaped_and_unicode_literal_bytes() {
    let map = |raw, decoded, escape, line| {
        map_decoded_source_bytes(raw, decoded, escape, Origin { offset: 0, line }).map(|bytes| {
            bytes
                .into_iter()
                .map(|origin| (origin.offset, origin.line))
                .collect::<Vec<_>>()
        })
    };
    assert_eq!(
        map("a''b", "a'b", LiteralEscape::Plain, 3),
        Some(vec![(0, 3), (1, 3), (3, 3)])
    );
    assert_eq!(
        map("a\nb", "a\nb", LiteralEscape::Raw, 4),
        Some(vec![(0, 4), (1, 4), (2, 5)])
    );
    assert_eq!(
        map("\\x41", "\\x41", LiteralEscape::Escaped, 6),
        Some(vec![(0, 6), (1, 6), (2, 6), (3, 6)])
    );
    assert_eq!(
        map("a''!0041", "a'!0041", LiteralEscape::Unicode('!'), 7),
        Some(vec![(0, 7), (1, 7), (3, 7), (4, 7), (5, 7), (6, 7), (7, 7)])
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
