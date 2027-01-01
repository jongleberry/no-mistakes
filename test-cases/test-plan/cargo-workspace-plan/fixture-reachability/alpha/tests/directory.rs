#[test]
fn reads_directory() {
    let _ = std::fs::read_dir(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/fixtures")).unwrap();
}
