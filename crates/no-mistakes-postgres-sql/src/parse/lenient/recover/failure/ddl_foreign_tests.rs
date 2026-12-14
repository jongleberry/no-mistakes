use super::valid;
use sqlparser::{dialect::PostgreSqlDialect, tokenizer::Tokenizer};

fn fixture(name: &str) -> &'static str {
    match name {
        "valid" => include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../fixtures/postgres-facts/source/ddl-foreign/valid.sql"
        )),
        _ => include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../fixtures/postgres-facts/source/ddl-foreign/invalid.sql"
        )),
    }
}

fn recognized(sql: &str) -> bool {
    let tokens = Tokenizer::new(&PostgreSqlDialect {}, sql)
        .tokenize_with_location()
        .unwrap()
        .into_iter()
        .filter(|item| item.token != sqlparser::tokenizer::Token::SemiColon)
        .collect::<Vec<_>>();
    valid(&tokens)
}

#[test]
fn complete_foreign_utility_ddl_is_recognized() {
    let branches = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/postgres-facts/source/ddl-foreign/branches-valid.sql"
    ));
    for sql in fixture("valid")
        .lines()
        .chain(branches.lines())
        .filter(|line| !line.is_empty())
    {
        assert!(recognized(sql), "valid PostgreSQL 17 DDL rejected: {sql}");
    }
}

#[test]
fn malformed_foreign_utility_ddl_is_rejected() {
    let branches = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/postgres-facts/source/ddl-foreign/branches-invalid.sql"
    ));
    for sql in fixture("invalid")
        .lines()
        .chain(branches.lines())
        .filter(|line| !line.is_empty())
    {
        assert!(!recognized(sql), "malformed DDL accepted: {sql}");
    }
}

#[test]
fn dollar_quoted_do_recovers_foreign_partition_create_and_rename_as_first_command() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/postgres/schema-state/edge-cases/do_foreign_partition_first_command.sql"
    ));
    let facts = crate::extract_migration_facts(sql);
    let unexpected: Vec<_> = facts
        .unanalyzable_statements
        .iter()
        .filter(|item| item.procedural_body || !item.valid_unsupported)
        .collect();
    assert!(unexpected.is_empty(), "{unexpected:#?}");
    let state = crate::SchemaState::from_named_files(&[("do_foreign.sql", &facts)]);
    assert!(state.relation("public", "events_old").is_none());
    let archive = state
        .relation("public", "events_archive")
        .expect("renamed foreign partition should be recovered and replayed");
    assert_eq!(archive.kind, crate::SchemaRelationKind::ForeignTable);
    assert_eq!(
        archive.partition_of,
        Some(("public".to_string(), "events".to_string()))
    );
}
