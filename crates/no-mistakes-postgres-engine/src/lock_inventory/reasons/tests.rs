#[test]
fn sql_reason_markers_before_lexer_errors_are_preserved() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-lock-inventory/fixture/reason-lexer-error/locks.sql"
    ));
    assert_eq!(super::sql_markers(sql, "deadlock-safe:"), vec![(1, 4)]);
}
