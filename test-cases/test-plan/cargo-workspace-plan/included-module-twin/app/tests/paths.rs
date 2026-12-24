#[test]
fn a_path_has_a_separator() {
    assert!(engine::paths::separator().is_ascii());
}
