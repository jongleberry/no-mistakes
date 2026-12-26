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

#[test]
fn parser_leftovers_after_ctes() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/sql-relations/parser-leftovers/after_ctes.sql"
    ));
    check_joined_source(sql);
}

#[test]
fn parser_leftovers_inside_cte() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/sql-relations/parser-leftovers/inside_cte.sql"
    ));
    check_joined_source(sql);
}

#[test]
fn parser_leftovers_explained() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/sql-relations/parser-leftovers/explained.sql"
    ));
    check_joined_source(sql);
}

fn check_joined_source(sql: &str) {
    let statements = crate::parse_postgres_sql(sql).unwrap();
    let rendered = statements[0].to_string();
    assert!(rendered.contains("JOIN iris_prices"), "{rendered}");
    assert!(rendered.contains("THEN DELETE"));
    let facts = crate::template_relations::sql_statement_relations(sql).unwrap();
    assert!(!facts.unread_statement);
    for name in ["iris_feed", "iris_prices"] {
        assert!(
            facts
                .relations
                .iter()
                .any(|r| r.name == name && r.access == crate::access::SqlAccess::Read),
            "{facts:?}"
        );
    }
    assert!(
        facts
            .relations
            .iter()
            .any(|r| r.name == "iris_bins" && r.access == crate::access::SqlAccess::Write),
        "{facts:?}"
    );
}
