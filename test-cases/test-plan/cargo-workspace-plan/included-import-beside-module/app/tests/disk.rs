#[test]
fn disk_has_space() {
    assert!(engine::storage::free_space() > 0);
}
