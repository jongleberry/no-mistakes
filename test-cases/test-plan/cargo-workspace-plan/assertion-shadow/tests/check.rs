use std::debug_assert as assert;
fn value() -> bool { true }
mod child {
    use super::*;
    #[test]
    fn checks() {
        assert!(value(), "failed");
        debug_assert_eq!(value(), true);
    }
}
