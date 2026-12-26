#[test]
fn uses_shared_as_expr() {
    let rows = include!("cases/shared.rs");
    assert_eq!(rows.len(), 1);
}
