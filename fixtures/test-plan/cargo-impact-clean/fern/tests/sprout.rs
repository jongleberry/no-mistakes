mod common;

#[test]
fn sprout() {
    assert_eq!(fern::count(), 7);
    assert_eq!(include_str!("../data/growth.txt").trim(), "7");
    #[cfg(feature = "bloom")]
    assert_eq!(fern::count(), 7);
    assert_eq!(moss::size(), 7);
    assert_eq!(common::scale(), 7);
}
