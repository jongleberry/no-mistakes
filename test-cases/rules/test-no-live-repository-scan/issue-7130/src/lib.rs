proptest! {
    #[test]
    fn check(n in 0..10) {
        let mut cmd = std::process::Command::new("no-mistakes");
        cmd.arg("check").arg("--root").arg(env!("CARGO_MANIFEST_DIR")).output();
    }
}
