use demo::platform::name;

#[test]
fn is_named() {
    assert!(!name().is_empty());
}
