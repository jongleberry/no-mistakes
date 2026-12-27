#[derive(Debug)]
struct Value;
#[path = "support/equality.rs"]
mod equality;

mod child {
    use super::*;

    #[test]
    fn checks() {
        assert_eq!(Value, Value);
    }
}
