#[test]
fn reads_shared_library() {
    assert_eq!(ambiguous_left::ambiguous_api::VALUE, 1);
}
