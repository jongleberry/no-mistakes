#[test]
fn reads_exact_and_computed() {
    let name = std::env::var("CASE").unwrap_or_else(|_| "data.txt".to_string());
    let _ = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("fixtures")
            .join(name),
    );
    let _ = std::fs::read_to_string("fixtures/data.txt");
}
