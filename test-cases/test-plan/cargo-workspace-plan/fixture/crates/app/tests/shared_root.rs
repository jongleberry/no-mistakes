#[test]
fn reads_shared_root() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/");
    let _ = std::fs::read_dir(dir).unwrap();
}
