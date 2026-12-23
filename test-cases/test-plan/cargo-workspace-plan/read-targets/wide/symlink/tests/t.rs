#[test]
fn guard() {
    std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/data.rs")).ok();
}
