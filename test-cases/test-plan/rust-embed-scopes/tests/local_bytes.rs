macro_rules! include_bytes {
    ($path:literal) => { "synthetic" };
}

#[test]
fn ignores_path() {
    let data = include_bytes!("../src/bytes.sql");
    assert_eq!(data, "synthetic");
}
