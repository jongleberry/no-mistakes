#[test]
fn sounds_have_a_number() {
    assert!(engine::sounds::volume() > 0);
}
