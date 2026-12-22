use core_lib::price::total;

#[test]
fn total_is_one() {
    assert_eq!(total(), 1);
}
