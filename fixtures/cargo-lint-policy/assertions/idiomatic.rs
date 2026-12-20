#[test]
#[should_panic(expected = "assertion `left == right` failed")]
fn rejects_wrong_length() {
    let items = [1, 2];
    assert_eq!(items.len(), 3);
}
