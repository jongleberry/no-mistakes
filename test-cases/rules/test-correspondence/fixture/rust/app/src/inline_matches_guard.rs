fn enabled() -> bool { true }

#[cfg(all(feature = "test-support", test))]
mod tests {
    #[test]
    fn matches_guard() { assert!(matches!(Some(1), Some(1) if super::enabled())); }
}
