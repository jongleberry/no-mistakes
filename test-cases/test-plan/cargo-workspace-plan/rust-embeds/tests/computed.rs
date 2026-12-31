#[test]
fn computed() {
    let data = include_str!(concat!("../src/", "read.sql"));
    assert!(!data.is_empty());
}
