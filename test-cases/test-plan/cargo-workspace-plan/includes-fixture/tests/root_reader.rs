#[test]
fn reads_fixture_roots() {
    let _ = std::fs::read_dir(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures"))
        .unwrap();
    let _ = std::fs::read_dir("test-cases").unwrap();
}
