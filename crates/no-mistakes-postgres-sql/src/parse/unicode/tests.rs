use super::{decode_unicode_string, tokenize, tokenize_raw_unicode};

#[test]
fn preserves_raw_unicode_escapes_and_rejects_invalid_uescape_tokenization() {
    assert_eq!(decode_unicode_string("!0041", '!').as_deref(), Some("A"));
    assert!(tokenize("SELECT U&'\\D800'").is_empty());
    assert!(!tokenize_raw_unicode("SELECT U&identifier").is_empty());
    assert!(!tokenize_raw_unicode("SELECT U&'0041' UESCAPE marker").is_empty());
}

#[test]
fn tokenizes_uescape_markers_nested_comments_and_non_ascii_identifiers() {
    assert!(!tokenize("SELECT U&'!0041' UESCAPE '!'").is_empty());
    assert!(!tokenize("SELECT U&'0041' UESCAPE ''").is_empty());
    assert!(!tokenize("SELECT U&'0041' UESCAPE 'ab'").is_empty());
    assert!(!tokenize("SELECT U&'0041' UESCAPE").is_empty());
    assert!(!tokenize("SELECT U&'A\nB'").is_empty());
    assert!(!tokenize("SELECT /* /* nested */ x */ 1").is_empty());
    assert!(!tokenize("SELECT \"id\", _id, 你 FROM t").is_empty());
    assert!(!tokenize("SELECT U&'0041'").is_empty());
    assert!(tokenize("U & 'not-adjacent'")
        .iter()
        .all(|token| !matches!(token, sqlparser::tokenizer::Token::UnicodeStringLiteral(_))));
}

#[test]
fn malformed_procedural_escape_fragments_do_not_produce_tokens() {
    let cases = include_str!(
        "../../../../../fixtures/postgres-facts/source/ddl-compat/body-recovery/procedural-escape-errors.sql"
    );
    for sql in cases.split("\n\n") {
        assert!(
            super::tokenize_escape_continuations(sql, false).is_empty(),
            "{sql}"
        );
    }
}

#[test]
fn source_tokens_decode_continuations_after_an_escape_literal() {
    let sql = include_str!(
        "../../../../../fixtures/postgres-facts/source/ddl-compat/body-recovery/escape-continuation.sql"
    );
    let mut prepared = super::super::prepare_postgres_tokens(sql);
    crate::source::adjacent_strings::prepare(&mut prepared.tokens);
    let escaped: Vec<_> = prepared
        .tokens
        .iter()
        .filter_map(|token| match &token.token {
            sqlparser::tokenizer::Token::EscapedStringLiteral(value) => Some(value.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(escaped, ["first line\nsecond"]);
}

#[test]
fn unicode_tokenization_preserves_quotes_and_multiline_content() {
    use sqlparser::tokenizer::Token;
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/postgres-facts/source/regress-utilities/unicode-location-controls.sql"
    ));
    assert!(tokenize(sql).contains(&Token::UnicodeStringLiteral("a'b\nc".to_owned())));
    assert_eq!(
        super::location_offset(sql, 1, u64::MAX),
        Some(sql.find('\n').unwrap())
    );
    assert_eq!(
        super::location_offset(sql, 2, 2),
        Some(sql.find('\n').unwrap() + 2)
    );
}

#[test]
fn malformed_uescape_continuation_is_not_folded_into_alias() {
    for sql in [
        "SET CONSTRAINTS ALL DEFERRED;\nSELECT U&'a'\n'b' UESCAPE;",
        "DO $$ BEGIN PERFORM U&'\\0000' UESCAPE; END $$;",
    ] {
        assert!(!tokenize(sql).is_empty(), "{sql}");
        assert!(
            crate::extract_sql_statement_facts(sql).parse_failed,
            "{sql}"
        );
    }
    let neighbor = "SET CONSTRAINTS ALL DEFERRED;\nSELECT U&'a' UESCAPE; SELECT abs(-1);";
    let facts = crate::extract_sql_statement_facts(neighbor);
    assert!(facts.parse_failed);
    assert!(facts.function_calls.iter().any(|c| c.name_parts == ["abs"]));
}

#[test]
fn unicode_continuation_spans_reach_the_final_fragment() {
    use sqlparser::tokenizer::{Location, Token};
    let sql = include_str!(
        "../../../../../fixtures/postgres-facts/source/regress-utilities/unicode-recovery-edges.sql"
    );
    let tokens = super::tokenize_with_location(sql, false);
    let unicode = tokens
        .iter()
        .find(|token| matches!(token.token, Token::UnicodeStringLiteral(_)))
        .unwrap();
    assert_eq!(unicode.token, Token::UnicodeStringLiteral("AB".into()));
    assert_eq!(unicode.span.end, Location { line: 2, column: 6 });
    assert_eq!(
        tokens
            .iter()
            .filter(|token| matches!(token.token, Token::UnicodeStringLiteral(_)))
            .count(),
        1
    );
    assert!(tokens
        .iter()
        .any(|token| token.token == Token::SingleQuotedString("a".into())));
}
