use external_target as external_target;

#[test]
fn reads_self_named_import() {
    assert_eq!(external_target::api::VALUE, 1);
}
