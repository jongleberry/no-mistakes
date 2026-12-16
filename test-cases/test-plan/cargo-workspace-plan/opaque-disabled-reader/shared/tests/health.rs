#[test]
fn health() {
    let path = std::env::var("INPUT").unwrap();
    assert!(std::fs::read_to_string(path).is_ok());
}
