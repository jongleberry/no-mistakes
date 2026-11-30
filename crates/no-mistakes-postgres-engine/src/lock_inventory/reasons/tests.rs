#[test]
fn sql_reason_markers_before_lexer_errors_are_preserved() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-lock-inventory/fixture/reason-lexer-error/locks.sql"
    ));
    assert_eq!(super::sql_markers(sql, "deadlock-safe:"), vec![(1, 4)]);
}

#[test]
fn a_marker_can_include_a_literal_star() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-lock-inventory/fixture/reason-lexer-error/star-marker.sql"
    ));
    assert_eq!(
        super::sql_markers(sql, "* lock reason:"),
        vec![(1, 4), (4, 4), (8, 2)]
    );
    assert_eq!(
        super::sql_markers(sql, "lock reason:"),
        vec![(1, 6), (8, 4)]
    );
}
