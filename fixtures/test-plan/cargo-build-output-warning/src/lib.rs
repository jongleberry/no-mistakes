#[test]
fn loads_catalog() {
    assert!(include_str!("../web/catalog.ts").contains("lantern"));
}
