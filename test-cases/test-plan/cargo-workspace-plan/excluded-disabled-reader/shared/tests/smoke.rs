#[path = "smoke/child.rs"]
mod child;

#[test]
fn smoke() {
    assert!(!include_str!("mixed.rs").is_empty());
    assert!(!include_str!("disabled.rs").is_empty());
}
