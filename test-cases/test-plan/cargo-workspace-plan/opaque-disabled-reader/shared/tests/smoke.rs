#[test]
fn smoke() {
    assert!(!include_str!("disabled.rs").is_empty());
}
