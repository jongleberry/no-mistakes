#[test]
fn files_have_a_number() {
    assert!(engine::files::open() > 0);
}
