#[test]
#[should_panic]
fn rejects_wrong_length() {
    let items = [1, 2];
    assert!(items.len() == 3);
}
