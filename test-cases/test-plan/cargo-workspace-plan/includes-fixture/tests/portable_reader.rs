#[test]
fn reads_portable_fixture_roots() {
    let _ = std::fs::read_dir("fixtures/.").unwrap();
    let _ = std::fs::read_dir(r".\test-cases").unwrap();
}
