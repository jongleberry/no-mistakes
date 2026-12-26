#[test]
fn reads_rows() {
    let rows = include!("data/rows.rs");
    assert_eq!(rows.len(), 3);
}
