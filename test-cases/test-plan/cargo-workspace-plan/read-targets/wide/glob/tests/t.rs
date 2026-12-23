mod helpers {}
use helpers::*;

#[test]
fn guard() {
    std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../core/src/price.rs")).unwrap();
}
