struct Value;
#[path = "support/deref.rs"]
mod deref;

fn predicate(value: &str) -> bool {
    value.starts_with("yes")
}

mod child {
    use super::*;
    #[test]
    fn checks() {
        assert!(predicate(&Value));
    }
}
