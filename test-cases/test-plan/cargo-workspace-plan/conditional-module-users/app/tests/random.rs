#[test]
fn a_seed_is_given() {
    assert!(engine::random::seed() > 0);
}
