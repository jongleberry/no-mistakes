#[test]
fn includes_shared_fixture() {
    assert!(!include_str!("../../../fixtures/shared/data.json").is_empty());
    assert_eq!(alpha::shared_common::shared_data(), "alpha\n");
}
