#[test]
fn reads_named_case() {
    let _ = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("fixtures/cat/case")
            .join("data.txt"),
    )
    .unwrap();
}
