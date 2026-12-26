use super::greeting;

#[test]
fn says_hello() {
    assert_eq!(greeting(), "hello");
}
