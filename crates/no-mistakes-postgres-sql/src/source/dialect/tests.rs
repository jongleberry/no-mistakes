//! A table alias named `partition` and an empty select list are valid PostgreSQL.
use super::{dialect_for, PostgresSourceDialect};
use crate::source::{parse_postgres_source, PostgresSqlSource};
use serde_json::Value;
use sqlparser::dialect::Dialect;
use sqlparser::parser::Parser;
use sqlparser::tokenizer::Tokenizer;

fn saved(name: &str) -> String {
    let path = crate::test_support::fixture_root("postgres-unreserved-forms").join(name);
    std::fs::read_to_string(path).unwrap()
}

fn facts(sql: &str) -> Value {
    serde_json::to_value(parse_postgres_source(&PostgresSqlSource {
        file_name: None,
        sql: sql.to_owned(),
    }))
    .unwrap()
}

#[test]
fn both_parsers_accept_every_saved_form() {
    let cases: Vec<Value> = serde_json::from_str(&saved("accepted.json")).unwrap();
    for case in cases {
        let sql = case["sql"].as_str().unwrap();
        let facts = facts(sql);
        assert_eq!(facts["diagnostics"], serde_json::json!([]), "{sql}");
        assert_eq!(facts["statements"][0]["kind"], "select", "{sql}");
        let text = facts.to_string();
        assert!(text.contains(r#""value":"t""#), "{sql}: {text}");
        if let Some(alias) = case["alias"].as_str() {
            let alias = format!(r#""value":"{alias}""#);
            assert!(text.contains(&alias), "{sql}: {text}");
        }
        assert!(crate::parse_postgres_sql(sql).is_ok(), "{sql}");
    }
}

#[test]
fn partition_clauses_and_stray_commas_keep_their_result() {
    // Both columns were recorded with the parser before these forms were accepted.
    let cases: Vec<Value> = serde_json::from_str(&saved("unchanged.json")).unwrap();
    for case in cases {
        let sql = case["sql"].as_str().unwrap();
        assert_eq!(
            facts(sql)["diagnostics"].as_array().unwrap().is_empty(),
            case["source"].as_bool().unwrap(),
            "{sql}"
        );
        assert_eq!(
            crate::parse_postgres_sql(sql).is_ok(),
            case["strict"].as_bool().unwrap(),
            "{sql}"
        );
    }
}

#[test]
fn every_dialect_the_parsers_use_accepts_the_saved_forms() {
    let cases: Vec<Value> = serde_json::from_str(&saved("accepted.json")).unwrap();
    for case in cases {
        let sql = case["sql"].as_str().unwrap();
        let tokens = Tokenizer::new(&PostgresSourceDialect, sql)
            .tokenize_with_location()
            .unwrap();
        let strict = dialect_for(&tokens);
        // Without `partition`, the strict parser keeps the library's dialect.
        let strict = case["alias"].is_string().then_some(strict);
        let source: &dyn Dialect = &PostgresSourceDialect;
        for dialect in [Some(source), strict].into_iter().flatten() {
            let parsed = Parser::new(dialect)
                .with_tokens_with_locations(tokens.clone())
                .parse_statements();
            assert!(parsed.is_ok(), "{sql}: {parsed:?}");
        }
    }
}
