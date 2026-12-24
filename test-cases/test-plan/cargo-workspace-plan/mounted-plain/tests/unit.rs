mod common;
#[path = "../src/config.rs"]
mod config;

#[test]
fn is_positive() {
    assert!(config::code() > common::floor());
}
