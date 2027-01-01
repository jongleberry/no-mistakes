fn main() {
    let root = std::env::var("CARGO_MANIFEST_DIR").unwrap();
    let path = std::path::Path::new(&root).join("src/generated.rs");
    let _ = std::fs::read_to_string(path);
}
