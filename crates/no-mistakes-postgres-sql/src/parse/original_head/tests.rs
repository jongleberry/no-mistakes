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
    let mut drifted = Tokenizer::new(&PostgreSqlDialect {}, &tokenized)
        .tokenize_with_location()
        .unwrap();
    let last_semi = drifted
        .iter()
        .rposition(|t| t.to_string() == ";")
        .expect("trailing semicolon");
    drifted[last_semi].span.end.line = 999;
    OriginalHeads::capture(&drifted).restore(sql, sql, &tokenized, &map, &mut statements);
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
