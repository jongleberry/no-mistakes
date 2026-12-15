#[test]
fn unknown_root() {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let _ = root.join("fixtures/input.txt");
}
