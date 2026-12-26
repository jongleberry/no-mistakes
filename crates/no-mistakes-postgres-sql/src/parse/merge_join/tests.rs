use super::normalize;
use sqlparser::{dialect::PostgreSqlDialect, parser::Parser, tokenizer::Tokenizer};

#[test]
fn merge_joins_retains_action_and_source() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/sql-relations/merge-joins/source.sql"
    ));
    let dialect = PostgreSqlDialect {};
    let mut tokens = Tokenizer::new(&dialect, sql)
        .tokenize_with_location()
        .unwrap();
    normalize(&mut tokens);
    let statements = Parser::new(&dialect)
        .with_tokens_with_locations(tokens)
        .parse_statements()
        .expect("valid MERGE");
    assert_eq!(statements.len(), 2);
    assert!(statements[0].to_string().contains("JOIN iris_prices"));
    assert!(statements[1].to_string().contains("THEN DELETE"));
}
