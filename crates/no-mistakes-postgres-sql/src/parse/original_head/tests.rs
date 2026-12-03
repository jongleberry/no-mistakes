use super::*;
use sqlparser::{dialect::PostgreSqlDialect, tokenizer::Tokenizer};

#[test]
fn mismatched_source_views_preserve_the_entire_existing_failure() {
    let sql = std::fs::read_to_string(
        crate::test_support::rule_fixture_root("postgres-ddl-unanalyzable")
            .join("issue-2731/migrations/radix-heads.sql"),
    )
    .unwrap();
    let statements = super::super::parse_postgres_sql_lenient_with_sources(&sql, &sql);
    let before: Vec<_> = statements
        .iter()
        .map(|item| item.recovery_failure.clone())
        .collect();
    let tokens = Tokenizer::new(&PostgreSqlDialect {}, &sql)
        .tokenize_with_location()
        .unwrap();
    // Change one end at a time, including mid-head and radix-tail tokens.
    // Starts stay sorted, so restoration must reach each affected token rather
    // than rejecting the whole inventory at its first anchor.
    for at in 0..tokens.len() {
        let mut drifted = tokens.clone();
        drifted[at].span.end.line = 999;
        let mut statements = super::super::parse_postgres_sql_lenient_with_sources(&sql, &sql);
        OriginalHeads::capture(&drifted).restore(
            &sql,
            &sql,
            &sql,
            &HeadSourceMap::default(),
            &mut statements,
        );
        let after: Vec<_> = statements
            .iter()
            .map(|item| item.recovery_failure.clone())
            .collect();
        assert_eq!(after, before, "drifted token {at}");
    }
}

#[test]
fn synthetic_grouping_separators_keep_original_head_lexemes() {
    let sql = std::fs::read_to_string(
        crate::test_support::rule_fixture_root("postgres-ddl-unanalyzable")
            .join("issue-2731/migrations/group-rewrite-heads.sql"),
    )
    .unwrap();
    let (tokenized, map) = super::super::distinct_group::separate_with_head_map(&sql);
    let tokens = Tokenizer::new(&PostgreSqlDialect {}, &tokenized)
        .tokenize_with_location()
        .unwrap();
    let mut statements = super::super::parse_postgres_sql_lenient_with_sources(&sql, &sql);
    let before: Vec<_> = statements
        .iter()
        .map(|item| item.recovery_failure.clone())
        .collect();
    OriginalHeads::capture(&tokens).restore(&sql, &sql, &tokenized, &map, &mut statements);
    assert_eq!(
        statements
            .iter()
            .map(|item| item.recovery_failure.clone())
            .collect::<Vec<_>>(),
        before
    );
}

#[test]
fn radix_literal_heads_join_split_zero_and_suffix_tokens() {
    use sqlparser::tokenizer::{Location, Span, Token, TokenWithSpan, Word};
    let sql = "SELECT 0x1F FROM ; SELECT 0b101 FROM ; SELECT 0o77 FROM ;";
    let tokens = Tokenizer::new(&PostgreSqlDialect {}, sql)
        .tokenize_with_location()
        .unwrap();
    let mut statements = super::super::parse_postgres_sql_lenient_with_sources(sql, sql);
    OriginalHeads::capture(&tokens).restore(
        sql,
        sql,
        sql,
        &HeadSourceMap::default(),
        &mut statements,
    );
    let heads: Vec<_> = statements
        .iter()
        .filter_map(|item| item.recovery_failure.as_ref().map(|f| f.head.as_str()))
        .collect();
    assert!(heads.iter().any(|head| head.contains("0x1F")), "{heads:?}");
    assert!(heads.iter().any(|head| head.contains("0b101")), "{heads:?}");
    assert!(heads.iter().any(|head| head.contains("0o77")), "{heads:?}");

    let split_sql = "SELECT 0x1F FROM ;";
    let mut split_stmts =
        super::super::parse_postgres_sql_lenient_with_sources(split_sql, split_sql);
    let split_tokens = vec![
        TokenWithSpan::new(
            Token::Word(Word {
                value: "SELECT".into(),
                quote_style: None,
                keyword: sqlparser::keywords::Keyword::SELECT,
            }),
            Span::new(Location::new(1, 1), Location::new(1, 7)),
        ),
        TokenWithSpan::new(
            Token::Number("0".into(), false),
            Span::new(Location::new(1, 8), Location::new(1, 9)),
        ),
        TokenWithSpan::new(
            Token::Word(Word {
                value: "x1F".into(),
                quote_style: None,
                keyword: sqlparser::keywords::Keyword::NoKeyword,
            }),
            Span::new(Location::new(1, 9), Location::new(1, 12)),
        ),
    ];
    OriginalHeads::capture(&split_tokens).restore(
        split_sql,
        split_sql,
        split_sql,
        &HeadSourceMap::default(),
        &mut split_stmts,
    );
    assert_eq!(
        split_stmts[0]
            .recovery_failure
            .as_ref()
            .map(|f| f.head.as_str()),
        Some("SELECT 0x1F")
    );

    let mut without_chunks = super::super::parse_postgres_sql_lenient_with_sources(sql, sql);
    for item in &mut without_chunks {
        item.chunk_tokens = None;
    }
    OriginalHeads::capture(&tokens).restore(
        sql,
        sql,
        sql,
        &HeadSourceMap::default(),
        &mut without_chunks,
    );
    assert!(without_chunks
        .iter()
        .all(|item| item.recovery_failure.is_some()));
}

#[test]
fn chunk_end_drift_after_head_preserves_normalized_head_and_ratchet_text() {
    let sql = "SELECT DISTINCT(a), b, c, d, e, f, g FROM ;";
    let (tokenized, map) = super::super::distinct_group::separate_with_head_map(sql);
    let mut statements =
        super::super::parse_postgres_sql_lenient_with_sources(&tokenized, &tokenized);
    let before: Vec<_> = statements
        .iter()
        .map(|item| item.recovery_failure.clone())
        .collect();
    let mut drifted_chunk = false;
    for statement in &mut statements {
        if let Some(last) = statement
            .chunk_tokens
            .as_mut()
            .and_then(|chunk| std::sync::Arc::make_mut(chunk).last_mut())
        {
            last.span.end.line = 999;
            drifted_chunk = true;
        }
    }
    assert!(drifted_chunk);
    let tokens = Tokenizer::new(&PostgreSqlDialect {}, &tokenized)
        .tokenize_with_location()
        .unwrap();
    OriginalHeads::capture(&tokens).restore(sql, sql, &tokenized, &map, &mut statements);
    let after: Vec<_> = statements
        .iter()
        .map(|item| item.recovery_failure.clone())
        .collect();
    assert_eq!(after, before);
}

#[test]
fn empty_raw_sql_keeps_existing_failures() {
    let sql = "SELECT 0x1F, a FROM ;";
    let tokens = Tokenizer::new(&PostgreSqlDialect {}, sql)
        .tokenize_with_location()
        .unwrap();
    let mut statements = super::super::parse_postgres_sql_lenient_with_sources(sql, sql);
    let before: Vec<_> = statements
        .iter()
        .map(|item| item.recovery_failure.clone())
        .collect();
    OriginalHeads::capture(&tokens).restore(
        "",
        "",
        sql,
        &HeadSourceMap::default(),
        &mut statements,
    );
    let after: Vec<_> = statements
        .iter()
        .map(|item| item.recovery_failure.clone())
        .collect();
    assert_eq!(after, before);
}

#[test]
fn empty_or_backwards_recovery_chunk_keeps_the_prior_fingerprint() {
    let sql = "  SELECT FROM ;";
    let tokens = Tokenizer::new(&PostgreSqlDialect {}, sql)
        .tokenize_with_location()
        .unwrap();
    let first = tokens
        .iter()
        .find(|token| token.token.to_string() == "SELECT")
        .unwrap();
    let mut backwards = first.clone();
    backwards.span.end = Location::new(1, 1);
    for chunk in [vec![], vec![backwards]] {
        let mut statements = super::super::parse_postgres_sql_lenient_with_sources(sql, sql);
        let statement = statements
            .iter_mut()
            .find(|item| item.recovery_failure.is_some())
            .unwrap();
        let original = statement.recovery_failure.as_mut().unwrap();
        original.ratchet_text = "retained evidence".into();
        let before = original.clone();
        statement.chunk_tokens = Some(chunk.into());
        OriginalHeads::capture(&tokens).restore(
            sql,
            sql,
            sql,
            &HeadSourceMap::default(),
            &mut statements,
        );
        assert_eq!(statements[0].recovery_failure.as_ref(), Some(&before));
    }
}

#[test]
fn normalized_range_cannot_map_to_a_missing_source_line() {
    let normalized = SourceLines::new("SELECT\nFROM ;");
    let source = SourceLines::new("SELECT");
    let map = HeadSourceMap::default();
    assert_eq!(raw_span(0, 6, &map, &normalized, &source), Some((0, 6)));
    assert_eq!(raw_span(7, 11, &map, &normalized, &source), None);
    assert_eq!(raw_span(0, 11, &map, &normalized, &source), None);
}

#[test]
fn recovery_head_rejects_backwards_token_ranges() {
    let sql = "  SELECT FROM ;";
    let mut tokens = Tokenizer::new(&PostgreSqlDialect {}, sql)
        .tokenize_with_location()
        .unwrap();
    tokens
        .iter_mut()
        .find(|token| token.token.to_string() == "SELECT")
        .unwrap()
        .span
        .end = Location::new(1, 1);
    let mut statements = super::super::parse_postgres_sql_lenient_with_sources(sql, sql);
    let failure = statements[0].recovery_failure.as_mut().unwrap();
    failure.head = "original failure head".into();
    let before = failure.clone();

    OriginalHeads::capture(&tokens).restore(
        sql,
        sql,
        sql,
        &HeadSourceMap::default(),
        &mut statements,
    );

    assert_eq!(statements[0].recovery_failure.as_ref(), Some(&before));
}
