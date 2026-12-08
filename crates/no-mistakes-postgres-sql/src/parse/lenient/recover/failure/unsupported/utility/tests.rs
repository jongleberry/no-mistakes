use sqlparser::{dialect::PostgreSqlDialect, tokenizer::Tokenizer};

#[test]
fn malformed_utility_guards_reject_even_when_native_parser_accepts_a_prefix() {
    // sqlparser already admits this malformed EXPLAIN through its native path.
    // The fallback must still reject it rather than widen that admission.
    let fixture = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/postgres-facts/source/regress-utilities/malformed.sql"
    ))
    .to_owned()
        + include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../fixtures/postgres-facts/source/regress-utilities/guard-malformed.sql"
        ));
    for sql in fixture.lines() {
        let tokens = Tokenizer::new(&PostgreSqlDialect {}, sql.trim_end_matches(';'))
            .tokenize_with_location()
            .unwrap();
        assert!(!super::valid(&tokens), "{sql}");
    }
}

#[test]
fn postgres_regression_utility_witnesses_are_complete() {
    let fixture = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/postgres-facts/source/regress-utilities/corpus-valid.sql"
    ));
    for sql in fixture.lines().filter(|line| !line.starts_with("--")) {
        let tokens = Tokenizer::new(&PostgreSqlDialect {}, sql.trim_end_matches(';'))
            .tokenize_with_location()
            .unwrap();
        assert!(super::valid(&tokens), "{sql}");
        let facts = crate::extract_migration_facts(sql);
        assert!(
            facts
                .unanalyzable_statements
                .iter()
                .all(|item| item.valid_unsupported),
            "{sql}: {:?}",
            facts.unanalyzable_statements
        );
    }
}

#[test]
fn malformed_regression_utility_neighbors_are_rejected() {
    let fixture = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/postgres-facts/source/regress-utilities/corpus-invalid.sql"
    ));
    for sql in fixture.lines().filter(|line| !line.starts_with("--")) {
        let tokens = Tokenizer::new(&PostgreSqlDialect {}, sql.trim_end_matches(';'))
            .tokenize_with_location()
            .unwrap();
        assert!(!super::valid(&tokens), "{sql}");
    }
}

#[test]
fn vacuum_boolean_options_accept_signed_zero_and_plus_one_only() {
    for sql in [
        "VACUUM (VERBOSE +1) events",
        "VACUUM (VERBOSE +0) events",
        "VACUUM (VERBOSE -0) events",
    ] {
        let tokens = Tokenizer::new(&PostgreSqlDialect {}, sql)
            .tokenize_with_location()
            .unwrap();
        assert!(super::valid(&tokens), "{sql}");
    }
    for sql in ["VACUUM (VERBOSE -1) events", "VACUUM (VERBOSE +2) events"] {
        let tokens = Tokenizer::new(&PostgreSqlDialect {}, sql)
            .tokenize_with_location()
            .unwrap();
        assert!(!super::valid(&tokens), "{sql}");
    }
}

#[test]
fn escaped_and_unicode_string_continuations_preserve_decoding_and_boundaries() {
    let valid_fixture = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/postgres-facts/source/regress-utilities/string-continuations-valid.sql"
    ));
    for sql in valid_fixture
        .split(';')
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        let tokens = crate::parse::unicode::tokenize_escape_continuations(sql, false);
        assert!(super::valid(&tokens), "expected valid utility: {sql}");
        if sql.starts_with("VACUUM") {
            assert!(super::quiet(&tokens), "expected quiet utility: {sql}");
        }
        let with_semi = format!("{sql};");
        let facts = crate::extract_migration_facts(&with_semi);
        if sql.starts_with("VACUUM") {
            assert!(
                facts.unanalyzable_statements.is_empty(),
                "quiet VACUUM produced diagnostics: {sql}: {:?}",
                facts.unanalyzable_statements
            );
        } else {
            assert!(
                facts
                    .unanalyzable_statements
                    .iter()
                    .all(|item| item.valid_unsupported),
                "{sql}: {:?}",
                facts.unanalyzable_statements
            );
        }
    }

    let invalid_fixture = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/postgres-facts/source/regress-utilities/string-continuations-invalid.sql"
    ));
    for sql in invalid_fixture
        .split(';')
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        let tokens = crate::parse::unicode::tokenize_escape_continuations(sql, false);
        assert!(!super::valid(&tokens), "expected invalid utility: {sql}");
        assert!(!super::quiet(&tokens), "expected non-quiet utility: {sql}");
    }

    for (fixture, expected) in [(valid_fixture, true), (invalid_fixture, false)] {
        let sql = fixture
            .split(';')
            .map(str::trim)
            .find(|sql| {
                if expected {
                    sql.starts_with("VACUUM (VERBOSE E'tr'\n")
                } else {
                    sql.contains(r"\u12")
                }
            })
            .unwrap();
        let tokens = crate::parse::unicode::tokenize_with_location(sql, false);
        assert!(!tokens.is_empty(), "{sql}");
        assert_eq!(super::valid(&tokens), expected, "{sql}");
    }

    let many: Vec<_> = (0..2000)
        .flat_map(|_| {
            [
                sqlparser::tokenizer::TokenWithSpan::wrap(
                    sqlparser::tokenizer::Token::SingleQuotedString("x".to_string()),
                ),
                sqlparser::tokenizer::TokenWithSpan::wrap(sqlparser::tokenizer::Token::Whitespace(
                    sqlparser::tokenizer::Whitespace::Newline,
                )),
            ]
        })
        .collect();
    let code = super::strings::code_tokens(&many).unwrap();
    assert_eq!(code.len(), 1);
    assert_eq!(
        code[0].as_ref(),
        &sqlparser::tokenizer::Token::SingleQuotedString("x".repeat(2000))
    );
}

#[test]
fn a_string_after_leading_whitespace_has_no_preceding_fragment() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/postgres-facts/source/regress-utilities/literal-token.sql"
    ));
    let tokens = Tokenizer::new(&PostgreSqlDialect {}, sql)
        .tokenize_with_location()
        .unwrap();
    let code = super::strings::code_tokens(&tokens).unwrap();
    assert_eq!(code.len(), 1);
    assert_eq!(
        code[0].as_ref(),
        &sqlparser::tokenizer::Token::SingleQuotedString("control".to_owned())
    );
}

#[test]
fn vacuum_quoted_booleans_follow_postgres_def_get_boolean_spellings() {
    for value in ["true", "TRUE", "false", "on", "OFF"] {
        let sql = format!("VACUUM (ANALYZE '{value}') events");
        let tokens = crate::parse::unicode::tokenize_with_location(&sql, false);
        assert!(super::valid(&tokens), "expected valid: {sql}");
        assert!(super::quiet(&tokens), "expected quiet: {sql}");
    }
    for value in [
        "yes", "no", "1", "0", "t", "f", "y", "n", "of", " true ", "o", "maybe",
    ] {
        let sql = format!("VACUUM (ANALYZE '{value}') events");
        let tokens = crate::parse::unicode::tokenize_with_location(&sql, false);
        assert!(!super::valid(&tokens), "expected invalid: {sql}");
        assert!(!super::quiet(&tokens), "expected non-quiet: {sql}");
    }
}
