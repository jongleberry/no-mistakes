mod helpers;

#[test]
fn plain() {
    assert!(crate::helpers::fixture_root("fixtures").exists());
}
