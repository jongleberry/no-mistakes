#[test]
fn guard() {
    std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../../core/src")).unwrap();
}
