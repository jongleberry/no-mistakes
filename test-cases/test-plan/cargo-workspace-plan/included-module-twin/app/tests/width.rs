#[test]
fn a_line_has_columns() {
    assert!(engine::width::columns() > 0);
}
