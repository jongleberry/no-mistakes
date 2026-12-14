#[test]
fn nested_positive_order_caps_do_not_hide_uncapped_siblings() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-bounded-statements/fixture/sql/nested-positive-order.sql"
    ));
    assert!(no_mistakes_postgres_engine::parse_postgres_sql(sql).is_ok());
}
