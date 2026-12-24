use rstest::rstest;

#[rstest]
#[case(1)]
#[case(2)]
fn is_positive(#[case] number: u64) {
    assert!(number > 0);
}
