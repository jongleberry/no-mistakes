mod common;

#[test]
fn uses_flour() {
    assert_eq!(flour::grain::weight(), common::expected());
}
