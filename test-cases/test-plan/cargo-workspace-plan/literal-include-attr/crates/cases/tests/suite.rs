#[test]
fn uses_attr_fragment() {
    let rows = include!("cases/attr_cases.rs");
    assert_eq!(rows.len(), 1);
}
