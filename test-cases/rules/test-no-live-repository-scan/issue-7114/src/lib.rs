proptest! {
    #[test]
    fn check(n in 0..10) {
        let _ = std::fs::read_dir(env!("CARGO_MANIFEST_DIR"));
    }

    fn helper() {
        let _ = std::fs::read_dir(env!("CARGO_MANIFEST_DIR"));
    }
}
