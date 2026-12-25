#[test]
fn paths_have_a_separator() {
    assert!(engine::paths::separator() > 0);
}
