#[test]
fn uses_widget() {
    let super::Widget(value) = Default::default();
    assert_eq!(value, 0);
}
