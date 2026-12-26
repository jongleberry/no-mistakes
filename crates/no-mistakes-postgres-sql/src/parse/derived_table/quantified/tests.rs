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
