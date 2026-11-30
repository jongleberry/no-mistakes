use super::SqlCatalogUsage;
use sqlparser::{dialect::PostgreSqlDialect, parser::Parser};

#[test]
fn usage_distinguishes_wrapped_queries_positional_writes_and_table_functions() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-table-shape/fixture/catalog-usage/usage-reference-forms.sql"
    ));
    let statements = Parser::parse_sql(&PostgreSqlDialect {}, sql).unwrap();
    let usage = SqlCatalogUsage::collect(&statements);
    for table in [
        "planned_items",
        "prepared_items",
        "cursor_items",
        "positional_items",
        "actual_items",
    ] {
        assert!(usage.relations.contains(table), "missing {table}");
    }
    for column in ["item", "id", "payload", "ref"] {
        assert!(usage.columns.contains(column), "missing {column}");
    }
    assert!(usage.positional_writes.contains("positional_items"));
    assert!(usage.writes.is_empty());
    assert!(usage.functions.contains("public.independent_items"));
    assert!(!usage.relations.contains("public.independent_items"));
    assert!(!usage.relations.contains("public.function_with_subquery"));
}
