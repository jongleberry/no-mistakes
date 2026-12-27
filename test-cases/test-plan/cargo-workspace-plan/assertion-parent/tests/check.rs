fn value() -> bool { true }
mod child {
    use super::*;
    #[test]
    fn checks() {
        assert!(value(), "failed");
        debug_assert!(value());
    }
}
