use internal_path::api::nested::VALUE;

#[test]
fn uses_the_external_child() {
    assert_eq!(VALUE, 1);
}
