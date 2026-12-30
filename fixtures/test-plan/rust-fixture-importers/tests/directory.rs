#[test]
fn reads_samples() {
    let _ = std::fs::read_dir(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/test-cases/directory")).unwrap();
}
