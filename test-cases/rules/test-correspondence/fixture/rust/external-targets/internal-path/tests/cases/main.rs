#[test]
fn inferred_directory_harness_reaches_the_package_library() {
    assert_eq!(internal_path::api::nested::VALUE, 1);
}
