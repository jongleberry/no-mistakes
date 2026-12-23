#[path = "../../shared/util.rs"]
mod util;

#[test]
fn loads() {
    assert!(!util::load("values.txt").is_empty());
}
