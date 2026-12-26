#[test]
fn uses_mixed_as_expr() {
    let rows = include!("cases/mixed.rs");
    assert_eq!(rows.len(), 1);
}
