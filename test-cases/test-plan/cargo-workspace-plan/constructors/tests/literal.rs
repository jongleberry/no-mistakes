mod helpers;

#[test]
fn literal() {
    let file = crate::helpers::fixture_root("fixtures").join("data.txt");
    assert!(file.exists());
}
