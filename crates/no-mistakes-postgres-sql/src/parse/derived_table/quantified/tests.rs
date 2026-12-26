use super::normalize;
use sqlparser::{dialect::PostgreSqlDialect, parser::Parser, tokenizer::Tokenizer};

#[test]
fn quantified_values_keep_both_rows() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/sql-relations/view-quantified/source.sql"
    ));
    let dialect = PostgreSqlDialect {};
    let mut tokens = Tokenizer::new(&dialect, sql)
        .tokenize_with_location()
        .unwrap();
    normalize(&mut tokens);
    let statements = Parser::new(&dialect)
        .with_tokens_with_locations(tokens)
        .parse_statements()
        .expect("valid VALUES operands");
    assert_eq!(statements.len(), 2);
    for statement in statements {
        assert!(
            statement.to_string().contains("VALUES (1, 2), (3, 4)"),
            "{statement}"
        );
    }
}

#[test]
fn parser_leftovers_nested_values() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/sql-relations/parser-leftovers/nested_values.sql"
    ));
    let statements = crate::parse_postgres_sql(sql).unwrap();
    let rendered = statements[0].to_string();
    assert_eq!(
        rendered.matches("SELECT * FROM (VALUES").count(),
        2,
        "{rendered}"
    );
    assert!(rendered.contains("VALUES (1), (2)"));
    let facts = crate::template_relations::sql_statement_relations(sql).unwrap();
    assert!(!facts.unread_statement);
    assert!(facts
        .relations
        .iter()
        .any(|r| r.name == "iris_flags" && r.access == crate::access::SqlAccess::Write));
}

#[test]
fn malformed_nested_values_stay_invalid() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/sql-relations/parser-leftovers/malformed.sql"
    ));
    assert!(crate::parse_postgres_sql(sql).is_err());
}
