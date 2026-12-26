#[test]
fn uses_shared_b() {
    let rows = include!("../../shared/cases.rs");
    assert_eq!(rows.len(), pkg_b::b());
}
