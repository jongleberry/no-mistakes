#[cfg(not(windows))]
#[test]
fn volume_has_a_level() {
    assert!(engine::volume::level() > 0);
}
