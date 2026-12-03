use super::super::{parse_postgres_sql, parse_postgres_sql_with_function_sources};
use sqlparser::ast::Statement;

const VALID: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../fixtures/postgres-facts/source/ddl-compat/valid.sql"
));
const INVALID: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../fixtures/postgres-facts/source/ddl-compat/invalid.sql"
));

#[test]
fn compatibility_ddl_is_complete_in_strict_and_located_analysis() {
    let statements = parse_postgres_sql(VALID).expect("valid PostgreSQL utility DDL");
    assert_eq!(statements.len(), 15);
    assert!(matches!(statements[0], Statement::CreateType { .. }));
    assert!(matches!(statements[1], Statement::CreateTrigger(_)));
    assert!(matches!(statements[2], Statement::CreateTrigger(_)));
    assert!(matches!(statements[3], Statement::Comment { .. }));
    assert!(matches!(statements[6], Statement::CreateIndex(_)));
    let located = parse_postgres_sql_with_function_sources(VALID);
    assert_eq!(located.len(), 15);
    for statement in located {
        assert!(
            statement.recovery_failure.is_none(),
            "{:?}",
            statement.recovery_failure
        );
        assert!(statement.complete);
    }
}

#[test]
fn malformed_compatibility_ddl_is_not_silenced() {
    for sql in INVALID.lines() {
        assert!(
            parse_postgres_sql(sql).is_err(),
            "accepted invalid DDL: {sql}"
        );
        let located = parse_postgres_sql_with_function_sources(sql);
        assert!(
            located
                .iter()
                .any(|statement| statement.recovery_failure.is_some()),
            "missing failure for invalid DDL: {sql}"
        );
    }
}

#[test]
fn utilities_recover_immediately_after_begin_and_conditional_guards() {
    for (wrapper, sql) in [
        (
            "do",
            include_str!(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../fixtures/postgres-facts/source/ddl-compat/guarded-do.sql"
            )),
        ),
        (
            "function",
            include_str!(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../fixtures/postgres-facts/source/ddl-compat/guarded-function.sql"
            )),
        ),
    ] {
        let facts = crate::migration::extract_migration_facts(sql);
        assert!(
            facts.unanalyzable_statements.is_empty(),
            "{wrapper}: {:?}",
            facts.unanalyzable_statements
        );
        assert_eq!(facts.indexes.len(), 1, "{wrapper}");
        assert!(
            facts
                .declared_identifiers
                .iter()
                .any(|identifier| identifier.name == "state"),
            "{wrapper}: {:?}",
            facts.declared_identifiers
        );
    }
}

#[test]
fn malformed_utility_guards_and_suffixes_keep_source_failures() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/postgres-facts/source/ddl-compat/guarded-invalid.sql"
    ));
    let facts = crate::migration::extract_migration_facts(sql);
    let lines: Vec<_> = facts
        .unanalyzable_statements
        .iter()
        .map(|failure| failure.line)
        .collect();
    assert_eq!(lines, [1, 2, 3, 4]);
    assert!(facts.indexes.is_empty());
}

#[test]
fn null_metadata_comments_are_complete_without_inventing_values() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/postgres-facts/source/ddl-compat/edge-valid.sql"
    ));
    let statements = parse_postgres_sql(sql).expect("NULL removes metadata comments");
    assert_eq!(statements.len(), 2);
    assert!(matches!(
        statements[0],
        Statement::Discard {
            object_type: sqlparser::ast::DiscardObject::PLANS,
        }
    ));
    assert!(matches!(
        statements[1],
        Statement::Comment { comment: None, .. }
    ));
    let located = parse_postgres_sql_with_function_sources(sql);
    assert_eq!(located.len(), 2);
    assert!(located
        .iter()
        .all(|statement| statement.complete && statement.recovery_failure.is_none()));
    let facts = crate::migration::extract_migration_facts(sql);
    assert!(facts.unanalyzable_statements.is_empty());
}

#[test]
fn incomplete_metadata_clauses_remain_parse_failures_with_original_heads() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/postgres-facts/source/ddl-compat/metadata-invalid.sql"
    ));
    for source in sql.lines() {
        assert!(parse_postgres_sql(source).is_err(), "accepted {source}");
        let located = parse_postgres_sql_with_function_sources(source);
        let failure = located
            .iter()
            .find_map(|statement| statement.recovery_failure.as_ref())
            .unwrap_or_else(|| panic!("missing failure: {source}"));
        assert_eq!((failure.line, failure.column), (1, 1), "{source}");
        assert!(
            failure
                .head
                .starts_with(source.split_whitespace().next().unwrap()),
            "{source}: {}",
            failure.head
        );
    }
}

#[test]
fn malformed_attachment_and_like_tokens_cannot_supply_schema_edges() {
    use sqlparser::dialect::PostgreSqlDialect;
    use sqlparser::tokenizer::Tokenizer;

    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/postgres-facts/source/ddl-compat/invalid-schema-copies.sql"
    ));
    for statement in sql.lines() {
        let tokens = Tokenizer::new(&PostgreSqlDialect {}, statement)
            .tokenize_with_location()
            .unwrap();
        assert!(parse_postgres_sql(statement).is_err(), "{statement}");
        if statement.starts_with("ALTER INDEX") {
            assert!(super::parse_index_attach(&tokens).is_none(), "{statement}");
        } else {
            assert!(super::table_like_copies(&tokens).is_empty(), "{statement}");
        }
    }
}

#[test]
fn compatibility_guards_keep_non_like_tables_and_malformed_comments_separate() {
    use sqlparser::dialect::PostgreSqlDialect;
    use sqlparser::tokenizer::Tokenizer;

    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/postgres-facts/source/ddl-compat/scoped-guard-inputs.sql"
    ));
    for (offset, statement) in sql.lines().enumerate() {
        let tokens = Tokenizer::new(&PostgreSqlDialect {}, statement)
            .tokenize_with_location()
            .unwrap();
        if offset < 2 {
            assert!(matches!(
                parse_postgres_sql(statement).unwrap().as_slice(),
                [Statement::CreateTable(_)]
            ));
            assert!(super::table_like_copies(&tokens).is_empty(), "{statement}");
        } else {
            assert!(parse_postgres_sql(statement).is_err(), "{statement}");
            assert!(
                super::relation_object_comment(&tokens).is_none(),
                "{statement}"
            );
        }
    }
}

#[test]
fn incomplete_analyze_and_identity_options_are_not_rewritten_as_complete_ddl() {
    use sqlparser::dialect::PostgreSqlDialect;
    use sqlparser::tokenizer::{Token, Tokenizer};

    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/postgres-facts/source/ddl-compat/incomplete_utility_operands.sql"
    ));
    for statement in sql.lines() {
        let tokens: Vec<_> = Tokenizer::new(&PostgreSqlDialect {}, statement)
            .tokenize_with_location()
            .unwrap()
            .into_iter()
            .filter(|token| !matches!(token.token, Token::Whitespace(_) | Token::SemiColon))
            .collect();
        let rewritten = if statement.starts_with("ANALYZE") {
            super::analyze::rewrite(&tokens)
        } else {
            super::sequence::rewrite(&tokens)
        };
        assert!(rewritten.is_none(), "{statement}");
        assert!(parse_postgres_sql(statement).is_err(), "{statement}");
    }
}

#[test]
fn incomplete_located_materialized_view_suffix_does_not_prove_no_data() {
    use sqlparser::dialect::PostgreSqlDialect;
    use sqlparser::tokenizer::Tokenizer;

    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/postgres-facts/source/ddl-compat/materialized_data_evidence.sql"
    ));
    let statements = parse_postgres_sql(sql).unwrap();
    let [Statement::CreateView(view)] = statements.as_slice() else {
        panic!("{statements:?}");
    };
    let tokens = Tokenizer::new(&PostgreSqlDialect {}, sql)
        .tokenize_with_location()
        .unwrap();
    assert!(super::materialized_view::without_data(view, &tokens));
    assert!(!super::materialized_view::without_data(view, &[]));
    for first in ["NO", "DATA"] {
        let start = tokens
            .iter()
            .position(|token| super::word(token, first))
            .unwrap();
        assert!(
            !super::materialized_view::without_data(view, &tokens[start..]),
            "{first}"
        );
    }
}
