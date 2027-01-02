macro_rules! include_str {
    ($path:literal) => { "synthetic" };
}

#[test]
fn ignores_path() {
    let data = include_str!("../src/str.sql");
    assert_eq!(data, "synthetic");
}
