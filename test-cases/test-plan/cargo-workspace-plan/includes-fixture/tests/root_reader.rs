#[test]
fn reads_fixture_roots() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures");
    let _ = std::fs::read_dir(root).unwrap();
    let _ = std::fs::read_dir("test-cases").unwrap();
}
