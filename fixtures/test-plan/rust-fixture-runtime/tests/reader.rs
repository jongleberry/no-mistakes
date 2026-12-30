#[test]
fn reads_settings() {
    let _ = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/settings.json")).unwrap();
}
