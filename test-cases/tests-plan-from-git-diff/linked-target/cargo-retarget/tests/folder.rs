#[test]
fn reads_fixture() {
    let _ = std::fs::read_dir(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/nested"),
    )
    .unwrap();
}
