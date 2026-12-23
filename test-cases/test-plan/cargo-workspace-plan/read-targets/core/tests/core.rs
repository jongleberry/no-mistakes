#[test]
fn totals() {
    assert_eq!(core_lib::price::total(), 1);
    assert_eq!(core_lib::tax::rate(), 2);
}
