#[test]
fn reads_data() {
    let _ = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/fixtures/data.ts")).unwrap();
}
