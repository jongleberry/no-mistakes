#[test]
fn reads_fixture() {
    let _ = std::fs::read_to_string("fixtures/nested/item.json").unwrap();
}
