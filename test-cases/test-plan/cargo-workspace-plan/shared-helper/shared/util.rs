pub fn load(name: &str) -> String {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../data");
    std::fs::read_to_string(root.join(name)).unwrap()
}
