#[test]
fn reads_named_case() {
    let name = std::env::var("CASE_NAME").unwrap_or_else(|_| "data.txt".into());
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("fixtures/cat/case")
        .join(name);
    let _ = std::fs::read_to_string(path).unwrap();
}
