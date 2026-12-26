#[test]
fn uses_nested_read() {
    let rows = include!("cases/nested_read.rs");
    assert_eq!(rows.len(), 1);
}
