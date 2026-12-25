#[test]
fn time_has_started() {
    assert!(engine::clock::now() > 0);
}
