#[test]
fn clock_have_a_number() {
    assert!(engine::clock::now() > 0);
}
