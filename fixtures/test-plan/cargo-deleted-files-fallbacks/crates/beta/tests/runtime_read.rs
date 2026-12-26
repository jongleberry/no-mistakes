#[test]
fn reads_fixture_at_runtime() {
    let text = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/shared/data.json"),
    )
    .unwrap();
    assert!(!text.is_empty());
}
