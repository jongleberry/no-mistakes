#[test]
fn reads_external_library() {
    assert_eq!(external_target::api::VALUE, 1);
}
