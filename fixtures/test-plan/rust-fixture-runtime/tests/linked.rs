#[test]
fn reads_linked_samples() {
    let _ = std::fs::read_dir(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/test-cases")).unwrap();
}
