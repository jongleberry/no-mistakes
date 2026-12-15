#[test]
fn computed() {
    let category = std::env::var("CATEGORY").unwrap_or_else(|_| "category".into());
    let file = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join(category)
        .join("fixtures/input.json");
    assert!(file.exists());
}
