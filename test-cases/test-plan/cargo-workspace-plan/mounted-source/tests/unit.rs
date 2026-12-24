#[path = "../src/config.rs"]
mod config;

#[test]
fn is_positive() {
    assert!(config::code() > 0);
}
