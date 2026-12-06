use super::peel_do_body;
use super::schema::{recover as recover_schema_ddl, start_in};
use sqlparser::dialect::PostgreSqlDialect;
use sqlparser::tokenizer::{Token, Tokenizer};

fn schema_ddl_start(tokens: &[Token]) -> Option<usize> {
    start_in(tokens, false, false)
}

#[test]
fn recovers_only_complete_postgres_partition_transitions() {
    let sql = std::fs::read_to_string(
        crate::test_support::rule_fixture_root("postgres-bounded-statements")
            .join("sql/temporary-partition-parse-controls.sql"),
    )
    .unwrap();
    assert!(crate::parse_postgres_sql(&sql).is_err());
    let statements = crate::parse::parse_postgres_sql_lenient(&sql);
    assert_eq!(
        statements.iter().map(partition_label).collect::<Vec<_>>(),
        [
            "DetachOf", "DetachOf", "DetachOf", "AttachOf", "AttachOf", "AttachOf", "AttachOf",
            "Add",
        ]
    );
    let ordinary = sql
        .lines()
        .find(|line| line.starts_with("ALTER TABLE accounts ADD COLUMN"))
        .unwrap();
    assert!(super::partition::recover_partition_change(&tokens(ordinary), None, true).is_none());
}

#[test]
fn recovers_only_structurally_valid_partition_bounds() {
    let sql = std::fs::read_to_string(
        crate::test_support::rule_fixture_root("postgres-bounded-statements")
            .join("sql/temporary-partition-bound-controls.sql"),
    )
    .unwrap();
    let statements = crate::parse::parse_postgres_sql_lenient(&sql);
    assert_eq!(
        statements.iter().map(partition_label).collect::<Vec<_>>(),
        ["AttachOf", "AttachOf", "AttachOf", "Attach", "AttachOf", "AttachOf",]
    );
}

fn partition_label(statement: &sqlparser::ast::Statement) -> &'static str {
    let sqlparser::ast::Statement::AlterTable(table) = statement else {
        return "Other";
    };
    match table.operations.first() {
        Some(sqlparser::ast::AlterTableOperation::DetachPartitionOf { .. }) => "DetachOf",
        Some(sqlparser::ast::AlterTableOperation::DetachPartition { .. }) => "Detach",
        Some(sqlparser::ast::AlterTableOperation::AttachPartitionOf { .. }) => "AttachOf",
        Some(sqlparser::ast::AlterTableOperation::AttachPartition { .. }) => "Attach",
        Some(sqlparser::ast::AlterTableOperation::AddColumn { .. }) => "Add",
        _ => "Other",
    }
}

fn tokens(sql: &str) -> Vec<Token> {
    Tokenizer::new(&PostgreSqlDialect {}, sql)
        .tokenize()
        .expect("tokenize")
}

#[test]
fn peel_do_body_reads_dollar_quote_and_optional_language() {
    assert_eq!(
        peel_do_body(&tokens("DO $$ ALTER TABLE t ADD COLUMN id int; $$")),
        Some(" ALTER TABLE t ADD COLUMN id int; ".to_string())
    );
    assert_eq!(
        peel_do_body(&tokens("DO LANGUAGE plpgsql $body$ SELECT 1; $body$")),
        Some(" SELECT 1; ".to_string())
    );
}

#[test]
fn peel_do_body_accepts_only_complete_trailing_plpgsql_language() {
    let sql = std::fs::read_to_string(
        crate::test_support::rule_fixture_root("postgres-bounded-statements")
            .join("sql/temporary-partition-do-language-controls.sql"),
    )
    .unwrap();
    let mut forms = sql.lines().filter(|line| line.starts_with("DO "));
    let body = |line: &str| peel_do_body(&tokens(line.trim_end_matches(';')));
    assert_eq!(body(forms.next().unwrap()), Some(" SELECT 1 ".to_string()));
    assert!(forms.all(|line| body(line).is_none()));
}

#[test]
fn peel_do_body_rejects_non_do_and_malformed_language() {
    assert!(peel_do_body(&tokens("CREATE TABLE t (id int)")).is_none());
    assert!(peel_do_body(&tokens("DO")).is_none());
    assert!(peel_do_body(&tokens("DO LANGUAGE")).is_none());
    assert!(peel_do_body(&tokens("DO LANGUAGE ;")).is_none());
    assert!(peel_do_body(&tokens("DO LANGUAGE plpgsql")).is_none());
    assert!(peel_do_body(&tokens("DO LANGUAGE plpgsql;")).is_none());
    assert!(peel_do_body(&tokens("DO plpgsql")).is_none());
    assert!(peel_do_body(&tokens(
        "DO $$ ALTER TABLE t ADD COLUMN id int $$ unexpected"
    ))
    .is_none());
    assert!(peel_do_body(&[]).is_none());
}

#[test]
fn schema_ddl_start_finds_alter_create_and_unique_index() {
    assert!(schema_ddl_start(&tokens(
        "IF THEN ALTER TABLE t ADD CONSTRAINT c CHECK (true) NOT VALID"
    ))
    .is_some());
    assert!(schema_ddl_start(&tokens("BEGIN CREATE TABLE t (id int)")).is_some());
    assert!(schema_ddl_start(&tokens("BEGIN CREATE INDEX t_id ON t (id)")).is_some());
    assert!(schema_ddl_start(&tokens("BEGIN CREATE UNIQUE INDEX t_id ON t (id)")).is_some());
    assert!(schema_ddl_start(&tokens("BEGIN DROP INDEX idx_t")).is_some());
    assert!(schema_ddl_start(&tokens("BEGIN DROP TABLE t")).is_some());
    assert!(schema_ddl_start(&tokens("BEGIN CREATE VIEW v AS SELECT 1")).is_some());
    assert!(schema_ddl_start(&tokens("BEGIN CREATE MATERIALIZED VIEW v AS SELECT 1")).is_some());
    assert!(schema_ddl_start(&tokens("BEGIN TRUNCATE TABLE t")).is_some());
    assert!(schema_ddl_start(&tokens("BEGIN DROP VIEW v")).is_some());
    assert!(schema_ddl_start(&tokens("BEGIN DROP MATERIALIZED VIEW v")).is_some());
}

#[test]
fn schema_ddl_start_accepts_utilities_but_skips_unrelated_or_incomplete_sql() {
    assert!(schema_ddl_start(&tokens("ALTER INDEX t_id RENAME TO t_id2")).is_some());
    assert!(schema_ddl_start(&tokens("CREATE TYPE t AS ENUM ('a')")).is_some());
    assert!(schema_ddl_start(&tokens("CREATE UNIQUE")).is_none());
    assert!(schema_ddl_start(&tokens("CREATE")).is_none());
    assert!(schema_ddl_start(&tokens("ALTER")).is_none());
    assert!(schema_ddl_start(&tokens("SELECT 1")).is_none());
    assert!(schema_ddl_start(&tokens("DROP TYPE t")).is_none());
    assert!(schema_ddl_start(&tokens("DROP")).is_none());
}

#[test]
fn recover_schema_ddl_parses_or_skips_trailing_junk() {
    let parsed = recover_schema_ddl(
        &tokens("IF THEN ALTER TABLE t ADD CONSTRAINT c CHECK (true) NOT VALID"),
        None,
        true,
        false,
    )
    .expect("alter");
    assert!(matches!(
        parsed.statement,
        sqlparser::ast::Statement::AlterTable(_)
    ));
    assert!(recover_schema_ddl(&tokens("IF THEN ALTER TABLE"), None, true, false).is_none());
    assert!(matches!(
        recover_schema_ddl(
            &tokens("IF THEN CREATE UNIQUE INDEX t_id ON t (id)"),
            None,
            true,
            false
        )
        .expect("index")
        .statement,
        sqlparser::ast::Statement::CreateIndex(_)
    ));
}

#[test]
fn recover_chr_concatenations_as_sql() {
    let sql =
        "chr(85)||chr(80)||chr(68)||chr(65)||chr(84)||chr(69)||' items SET created_at = now()'";
    let expanded = super::super::expand_chr_encoded_sql(sql).expect("chr expansion");
    let statements = super::super::parse_postgres_sql_lenient(&expanded);
    assert_eq!(statements.len(), 1, "{statements:#?}");
    assert!(matches!(
        statements[0],
        sqlparser::ast::Statement::Update { .. }
    ));
    assert!(super::super::expand_chr_encoded_sql("chr (85)||' items SET x=1'").is_some());
}

#[test]
fn parse_chunks_recovers_chr_encoded_schema_after_ordinary_parse_fails() {
    let sql = "chr(67)||chr(82)||chr(69)||chr(65)||chr(84)||chr(69)||' TABLE t (id int)'";
    let statements = parse_chunks_with_sources(vec![tokens(sql)], &[], true);
    assert_eq!(statements.len(), 1, "{statements:#?}");
    assert!(matches!(
        statements[0].statement,
        sqlparser::ast::Statement::CreateTable(_)
    ));
}

#[test]
fn concatenated_strings_joins_dollar_quoted_literals() {
    assert_eq!(
        super::concatenated_strings(&tokens("$$CREATE$$ || $$ TABLE t (id int)$$")),
        Some("CREATE TABLE t (id int)".to_string())
    );
}

#[test]
fn parse_chunks_recovers_alter_when_begin_would_swallow_the_body() {
    let statements = parse_chunks_with_sources(
        vec![tokens(
        "BEGIN IF NOT EXISTS (SELECT 1) THEN ALTER TABLE t ADD CONSTRAINT c CHECK (true) NOT VALID",
        )],
        &[],
        true,
    );
    assert_eq!(statements.len(), 1, "{statements:#?}");
    assert!(matches!(
        statements[0].statement,
        sqlparser::ast::Statement::AlterTable(_)
    ));
}

#[test]
fn recovered_bodies_without_a_dollar_span_stay_put() {
    assert_eq!(
        super::locations::align_do_body(" SELECT 1", None),
        " SELECT 1"
    );
    assert_eq!(
        super::locations::align_do_body(" SELECT 1", Some(&[])),
        " SELECT 1"
    );
    assert_eq!(
        super::locations::align_chr_sql("SELECT\r\n1", None),
        "SELECT  1"
    );
}

#[test]
fn do_body_aligns_to_the_opening_dollar_quote() {
    let sql = "\nDO $$\nSELECT 1 OFFSET 2\n$$";
    let original = Tokenizer::new(&PostgreSqlDialect {}, sql)
        .tokenize_with_location()
        .unwrap();
    let body = peel_do_body(
        &original
            .iter()
            .map(|token| token.token.clone())
            .collect::<Vec<_>>(),
    )
    .unwrap();
    let padded = super::locations::align_do_body(&body, Some(&original));
    assert!(padded.contains("\nSELECT 1 OFFSET 2\n"), "{padded:?}");
    let select = padded.find("SELECT").unwrap();
    let prefix = &padded[..select];
    // One newline for the DO line, then padding to the column after `$$`
    // (column 4 + 2 opener bytes - 1), then the body's own leading newline.
    assert_eq!(prefix, "\n     \n");
    assert_eq!(
        super::locations::align_chr_sql("A\nB", Some(&original)),
        "\nA B"
    );
}

fn parse_chunks_with_sources(
    chunks: Vec<Vec<Token>>,
    original: &[sqlparser::tokenizer::TokenWithSpan],
    allow: bool,
) -> Vec<super::LocatedStatement> {
    super::parse_chunks_with_function_calls(
        chunks,
        original,
        allow,
        false,
        &crate::parse::RecursiveViews::default(),
    )
    .into_iter()
    .filter(|located| !located.function_projection)
    .collect()
}

#[test]
fn decoded_literal_sql_does_not_certify_utility_recovery() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/postgres-facts/source/regress-utilities/decoded-literal-with-vacuum.sql"
    ));
    let parsed = crate::parse::parse_postgres_sql_with_function_sources(sql);
    assert!(
        !crate::parse::LocatedStatement::is_complete_utility_recovery(&parsed),
        "{parsed:#?}"
    );
    assert!(
        parsed.iter().any(
            |item| matches!(item.statement, sqlparser::ast::Statement::Query(_))
                && item.decoded_literal
        ),
        "decoded literal query facts should survive with decoded_literal = true: {parsed:#?}"
    );
    assert!(
        crate::extract_sql_statement_facts(sql).parse_failed,
        "decoded literal must fail whole-file utility certification"
    );

    let quoted_vacuum = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/postgres-facts/source/regress-utilities/quoted-vacuum.sql"
    ));
    let parsed = crate::parse::parse_postgres_sql_with_function_sources(quoted_vacuum);
    assert!(parsed
        .iter()
        .any(|item| item.function_projection && item.decoded_literal));
    assert!(!crate::parse::LocatedStatement::is_complete_utility_recovery(&parsed));
    assert!(crate::extract_sql_statement_facts(quoted_vacuum).parse_failed);

    let vacuum_only =
        crate::parse::parse_postgres_sql_with_function_sources("VACUUM (VERBOSE) events;");
    assert!(
        crate::parse::LocatedStatement::is_complete_utility_recovery(&vacuum_only),
        "{vacuum_only:#?}"
    );
    assert!(!crate::extract_sql_statement_facts("VACUUM (VERBOSE) events;").parse_failed);
}

#[test]
fn top_level_perform_does_not_certify_utility_recovery() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/postgres-facts/source/regress-utilities/top-level-perform.sql"
    ));
    let parsed = crate::parse::parse_postgres_sql_with_function_sources(sql);
    assert!(parsed.iter().any(|item| item
        .recovery_failure
        .as_ref()
        .is_some_and(|failure| failure.line == 2)));
    assert!(parsed.iter().any(|item| matches!(
        item.statement,
        sqlparser::ast::Statement::Query(_)
    ) && item.utility_recovery
        == Some(crate::parse::lenient::source::UtilityRecovery::DoBody)));
    assert!(!crate::parse::LocatedStatement::is_complete_utility_recovery(&parsed));
    assert!(crate::extract_sql_statement_facts(sql).parse_failed);
}

#[test]
fn malformed_utility_chunks_keep_their_parse_failures() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/postgres-facts/source/regress-utilities/malformed-neighbors.sql"
    ));
    let facts = crate::extract_sql_statement_facts(sql);
    assert!(facts.parse_failed);
    let failures: Vec<_> = facts
        .parse_failures
        .iter()
        .map(|failure| failure.line)
        .collect();
    assert_eq!(failures, [2, 3]);
}

#[test]
fn prepared_and_recovered_vacuum_reject_unsupported_grammar() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/postgres-facts/source/regress-utilities/repeated-vacuum-option.sql"
    ));
    assert!(!sql.trim().is_empty());
    for statement in sql.lines().filter(|line| !line.trim().is_empty()) {
        assert!(
            crate::parse::PreparedSql::new(statement)
                .parse_policy()
                .is_err(),
            "{statement}"
        );
        assert!(
            crate::extract_sql_statement_facts(statement).parse_failed,
            "{statement}"
        );
        let schema = crate::extract_migration_facts(statement);
        assert!(
            schema
                .unanalyzable_statements
                .iter()
                .any(|failure| !failure.valid_unsupported),
            "{statement}: {schema:#?}"
        );
    }
}

#[test]
fn deep_procedural_header_keeps_failure_and_following_function() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/postgres-facts/source/regress-utilities/deep-procedural-header.sql"
    ));
    let facts = crate::extract_migration_facts(sql);
    assert!(!facts.unanalyzable_statements.is_empty());
    assert!(facts
        .function_calls
        .iter()
        .any(|call| call.name_parts == ["pg_sleep"]));
}

#[test]
fn prepared_vacuum_validates_original_command_words() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/postgres-facts/source/regress-utilities/vacuum-prepared-valid.sql"
    ));
    assert!(!sql.trim().is_empty());
    for statement in sql.lines().filter(|line| !line.trim().is_empty()) {
        let parsed = crate::parse::PreparedSql::new(statement)
            .parse_policy()
            .unwrap();
        assert!(
            matches!(parsed.first(), Some(sqlparser::ast::Statement::Vacuum(_))),
            "{statement}: {parsed:#?}"
        );
    }
}

#[test]
fn relation_reads_in_function_projections_do_not_certify_do_bodies() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/postgres-facts/source/regress-utilities/procedural-relation-read.sql"
    ));
    assert!(crate::extract_sql_statement_facts(sql).parse_failed);
    assert!(crate::extract_migration_facts(sql)
        .function_calls
        .iter()
        .any(|call| call.name_parts == ["pg_sleep"]));
}

#[test]
<<<<<<< HEAD
fn discarded_procedural_queries_block_do_certification() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/postgres-facts/source/regress-utilities/procedural-discarded-queries.sql"
    ));
    for (input, expected_complete) in sql.lines().map(|line| line.split_once(" -- ").unwrap()) {
        let facts = crate::extract_sql_statement_facts(input);
        assert_eq!(
            !facts.parse_failed,
            expected_complete == "complete",
            "{input}"
        );
    }
}

#[test]
fn empty_relation_reading_do_keeps_vacuum_script_incomplete() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/postgres-facts/source/regress-utilities/procedural-relations-after-utility.sql"
    ));
    let facts = crate::extract_sql_statement_facts(sql);
    assert!(facts.parse_failed);
    assert!(facts
        .parse_failures
        .iter()
        .any(|failure| failure.head == "DO" && failure.line == 2));
    assert!(crate::extract_migration_facts(sql)
        .unanalyzable_statements
        .is_empty());
}

#[test]
fn decoded_block_delimiters_leave_a_procedural_failure() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/postgres-facts/source/regress-utilities/decoded-block-delimiter.sql"
    ));
    for input in sql.lines() {
        assert!(
            crate::extract_sql_statement_facts(input).parse_failed,
            "{input}"
        );
        let failures = crate::extract_migration_facts(input).unanalyzable_statements;
        assert_eq!(failures.len(), 1, "{failures:#?}");
        assert!(failures[0].procedural_body, "{failures:#?}");
        assert_eq!(failures[0].head, "DO");
    }
}

#[test]
fn omitted_reads_and_invalid_controls_keep_procedural_recovery_incomplete() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/postgres-facts/source/regress-utilities/procedural-incomplete-read-or-lock.sql"
    ));
    assert_eq!(sql.lines().count(), 6);
    for statement in sql.lines() {
        let facts = crate::extract_sql_statement_facts(statement);
        assert!(facts.parse_failed, "{statement}");
    }
}

#[test]
fn standalone_raise_keeps_the_malformed_format_advisory() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/postgres-facts/source/ddl-compat/body-recovery/raise-standalone.sql"
    ));
    let facts = crate::extract_migration_facts(sql);
    assert_eq!(facts.unanalyzable_statements.len(), 1, "{facts:#?}");
    let failure = &facts.unanalyzable_statements[0];
    assert_eq!((failure.line, failure.column), (1, 19));
    assert!(failure.procedural_body);
    assert!(failure.statement_unanalyzable);
}

#[test]
fn procedural_if_guards_recover_calls_and_preserve_unprojected_reads() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/postgres-facts/source/ddl-compat/body-recovery/if-collation.sql"
    ));
    let facts = crate::extract_sql_statement_facts(sql);
    let reads: Vec<_> = facts
        .parse_failures
        .iter()
        .map(|failure| {
            (
                failure.line,
                failure.procedural_body,
                failure.schema_unanalyzable,
            )
        })
        .collect();
    assert_eq!(reads, [(2, true, false), (4, true, false)], "{facts:#?}");

    let migration = crate::extract_migration_facts(sql);
    for name in ["lower", "upper"] {
        assert!(
            migration
                .function_calls
                .iter()
                .any(|call| call.name_parts == [name]),
            "{migration:#?}"
        );
    }
    assert!(migration
        .tables
        .iter()
        .any(|table| table.table_name == "guarded_collation_action"));
}
