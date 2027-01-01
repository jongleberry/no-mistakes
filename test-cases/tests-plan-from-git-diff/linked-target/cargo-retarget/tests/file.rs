#[test]
fn reads_fixture() {
    let _ = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/nested/item.json"),
    )
    .unwrap();
}
