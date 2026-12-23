use super::recover_failed;
use crate::source::{parse_postgres_source, PostgresSqlSource};
use sqlparser::dialect::PostgreSqlDialect;
use sqlparser::parser::Parser;

#[test]
fn a_statement_rejected_past_the_new_forms_keeps_the_next_one() {
    let path = crate::test_support::fixture_root("postgres-unreserved-forms").join("recovery.sql");
    let facts = serde_json::to_value(parse_postgres_source(&PostgresSqlSource {
        file_name: None,
        sql: std::fs::read_to_string(path).unwrap(),
    }))
    .unwrap();
    assert_eq!(facts["diagnostics"].as_array().unwrap().len(), 6);
    assert_eq!(facts["statements"].as_array().unwrap().len(), 6);
}

#[test]
fn function_bodies_and_wrappers_keep_the_next_statement_too() {
    let path =
        crate::test_support::fixture_root("postgres-unreserved-forms").join("nested-recovery.sql");
    let facts = serde_json::to_value(parse_postgres_source(&PostgresSqlSource {
        file_name: None,
        sql: std::fs::read_to_string(path).unwrap(),
    }))
    .unwrap();
    let statements = facts["statements"].as_array().unwrap();
    assert_eq!(statements.len(), 6);
    for function in &statements[..2] {
        let children = &function["function"]["wrapper"]["statements"];
        assert_eq!(children.as_array().unwrap().len(), 1, "{function}");
        assert_eq!(children[0]["sql"], "SELECT 1;");
    }
}

#[test]
fn only_the_new_forms_stop_at_a_consumed_delimiter() {
    let next = |sql: &str, consumed: usize| {
        let mut parser = Parser::new(&PostgreSqlDialect {})
            .try_with_sql(sql)
            .unwrap();
        for _ in 0..consumed {
            parser.next_token();
        }
        recover_failed(&mut parser, 0, &[]);
        parser.peek_token().token.to_string()
    };
    assert_eq!(next("SELECT FROM; SELECT 1", 3), "SELECT");
    assert_eq!(next("SELECT * FROM; SELECT 1", 4), "EOF");
    assert_eq!(next("SELECT ON tables FROM; SELECT 1", 5), "EOF");
}
