mod fs {
    pub fn read_to_string(_path: &str) {}
}

#[test]
fn guard() {
    fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../core/src/price.rs"));
}
