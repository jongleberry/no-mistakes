#[test]
fn reads_computed_only() {
    let name = std::env::var("CASE").unwrap_or_else(|_| "data.txt".to_string());
    let _ = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("fixtures")
            .join(name),
    );
}
