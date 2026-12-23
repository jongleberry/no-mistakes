#[test]
fn guard() {
    let local = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/a.txt"));
    outside::load("inner/data.txt");
    assert!(local.is_ok());
}
