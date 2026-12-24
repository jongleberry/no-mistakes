#[test]
fn a_file_has_a_limit() {
    assert!(engine::files::limit() > 0);
}
