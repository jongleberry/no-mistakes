#[derive(Debug)]
struct Value;
#[path = "support/equality.rs"]
mod equality;

fn compare() -> bool { Value == Value }

mod child {
    use super::*;

    #[test]
    fn checks() {
        assert!(compare());
    }
}
