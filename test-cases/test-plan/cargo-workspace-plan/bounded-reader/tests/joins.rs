#[test]
fn dynamic_join_is_not_a_directory_read() {
    let name = std::env::var("CASE_NAME").unwrap_or_default();
    let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("fixtures")
        .join(name)
        .join("input.txt");
    let _ = std::fs::read_to_string(path);
}

#[test]
fn dynamic_literal_base_is_not_a_directory_read() {
    let name = std::env::var("CASE_NAME").unwrap_or_default();
    let _ = std::path::Path::new("fixtures").join(name);
}
