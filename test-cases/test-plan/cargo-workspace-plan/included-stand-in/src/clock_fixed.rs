pub fn now() -> u64 {
    7
}

#[test]
fn stands_still() {
    assert_eq!(now(), now());
}
