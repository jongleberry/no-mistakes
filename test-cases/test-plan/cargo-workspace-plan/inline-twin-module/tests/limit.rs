#[test]
fn a_file_has_a_limit() {
    assert!(demo::files::limit() > 0);
}
