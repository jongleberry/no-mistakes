mod helpers;

#[test]
fn computed() {
    let name = "data.txt";
    let file = crate::helpers::fixture_root("fixtures").join(name);
    assert!(file.exists());
}
