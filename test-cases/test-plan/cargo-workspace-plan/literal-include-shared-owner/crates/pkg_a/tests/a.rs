#[test]
fn uses_shared_a() {
    let rows = include!("../../shared/cases.rs");
    assert_eq!(rows.len(), pkg_a::a());
}
