#[test]
fn embedded_data() {
    assert!(include_str!("../web/data.ts").contains("42"));
}
