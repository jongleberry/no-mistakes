#[test]
fn uses_macro_fragment() {
    let rows = include!("cases/macro_cases.rs");
    assert_eq!(rows.len(), 1);
}
